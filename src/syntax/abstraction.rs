use crate::cor;
use crate::syntax::cst::{self, Child, TreeId, TreeKind};
use crate::syntax::error::{ExpectedChild, FoundChild, SyntaxError};
use crate::syntax::token::{TokenId, TokenKind};
use crate::util::arena::TotalMapBuilder;

pub fn abstract_module(module: &cst::Module) -> (cor::Program, cor::SourceMap, Vec<SyntaxError>) {
    ModuleAbstractor::new(module).run()
}

struct ModuleAbstractor<'src> {
    module: &'src cst::Module<'src>,
    functions: cor::FunctionArena,
    function_sources: TotalMapBuilder<cor::FunctionId, cor::FunctionSourceMap>,
    errors: Vec<SyntaxError>,
}

impl<'src> ModuleAbstractor<'src> {
    pub fn new(module: &'src cst::Module<'src>) -> Self {
        Self {
            module,
            functions: cor::FunctionArena::new(),
            function_sources: TotalMapBuilder::new(),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (cor::Program, cor::SourceMap, Vec<SyntaxError>) {
        self.abstract_module();

        let Self {
            module: _,
            functions,
            function_sources,
            errors,
        } = self;

        debug_assert_eq!(function_sources.len(), functions.len());

        let program = cor::Program { functions };
        let source_map = cor::SourceMap {
            functions: function_sources.build(),
        };

        (program, source_map, errors)
    }

    fn abstract_module(&mut self) {
        let root_id = self.module.root;
        let root = self.module.trees.get(root_id);

        if root.kind != TreeKind::Module {
            self.errors.push(SyntaxError::UnexpectedChild {
                expected: ExpectedChild::Tree(TreeKind::Module),
                found: FoundChild::Tree(root.kind),
                span: self.module.span_of(root_id),
            });
            return;
        }

        let mut cursor = ChildrenCursor::new(&root.children, self.module);
        while cursor.has_next() {
            match cursor.expect_tree(TreeKind::Function) {
                Ok(function) => {
                    let _ = cursor.expect_token(TokenKind::Semicolon);
                    self.abstract_function(function);
                }
                Err(err) => self.errors.push(err),
            }
        }
    }

    fn abstract_function(&mut self, function: TreeId) {
        match FunctionAbstractor::new(self.module, function).run() {
            Ok((function, function_source_map)) => {
                self.functions.push(function);
                self.function_sources.push(function_source_map);
            }
            Err(mut errs) => self.errors.append(&mut errs),
        }
    }
}

struct FunctionAbstractor<'src> {
    module: &'src cst::Module<'src>,
    function_tree: TreeId,
    name: Option<String>,
    name_tree: Option<TreeId>,
    binding_names: cor::BindingNameArena,
    bound_names: cor::BoundNameArena,
    expressions: cor::ExpressionArena,
    binding_name_sources: TotalMapBuilder<cor::BindingNameId, TreeId>,
    bound_name_sources: TotalMapBuilder<cor::BoundNameId, TreeId>,
    expression_sources: TotalMapBuilder<cor::ExpressionId, TreeId>,
    parameters: Vec<cor::BindingNameId>,
    body: Option<cor::ExpressionId>,
    errors: Vec<SyntaxError>,
}

impl<'src> FunctionAbstractor<'src> {
    pub fn new(module: &'src cst::Module<'src>, function_tree: TreeId) -> Self {
        Self {
            module,
            function_tree,
            name: None,
            name_tree: None,
            binding_names: cor::BindingNameArena::new(),
            bound_names: cor::BoundNameArena::new(),
            expressions: cor::ExpressionArena::new(),
            binding_name_sources: TotalMapBuilder::new(),
            bound_name_sources: TotalMapBuilder::new(),
            expression_sources: TotalMapBuilder::new(),
            parameters: Vec::new(),
            body: None,
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> Result<(cor::Function, cor::FunctionSourceMap), Vec<SyntaxError>> {
        self.abstract_function();

        if !self.errors.is_empty() {
            return Err(self.errors);
        }

        Ok((
            cor::Function {
                name: self.name.expect("no errors means name was found"),
                binding_names: self.binding_names,
                bound_names: self.bound_names,
                expressions: self.expressions,
                parameters: self.parameters,
                body: self.body.expect("no errors means body was lowered"),
            },
            cor::FunctionSourceMap {
                function: self.function_tree,
                name: self.name_tree.expect("no errors means name was found"),
                binding_names: self.binding_name_sources.build(),
                bound_names: self.bound_name_sources.build(),
                expressions: self.expression_sources.build(),
            },
        ))
    }

    fn abstract_function(&mut self) {
        let function = self.module.trees.get(self.function_tree);
        let mut cursor = ChildrenCursor::new(&function.children, self.module);

        if let Err(e) = cursor.expect_token(TokenKind::Let) {
            self.errors.push(e);
        }

        match cursor.expect_tree(TreeKind::Name) {
            Ok(name_tree) => {
                self.name_tree = Some(name_tree);
                self.name = self.unwrap_name_tree(name_tree);
            }
            Err(e) => self.errors.push(e),
        }

        if let Err(e) = cursor.expect_token(TokenKind::Colon) {
            self.errors.push(e);
        }

        match cursor.expect_tree(TreeKind::ParameterList) {
            Ok(parameter_list) => self.abstract_parameter_list(parameter_list),
            Err(e) => self.errors.push(e),
        }

        if let Err(e) = cursor.expect_token(TokenKind::Arrow) {
            self.errors.push(e);
        }

        if let Err(e) = cursor.expect_tree(TreeKind::TypeExpression) {
            self.errors.push(e);
        }

        if let Err(e) = cursor.expect_token(TokenKind::Equals) {
            self.errors.push(e);
        }

        match cursor.next_tree() {
            Ok(body) => self.body = self.abstract_expression(body),
            Err(e) => self.errors.push(e),
        }
    }

    fn abstract_parameter_list(&mut self, parameter_list: TreeId) {
        todo!()
    }

    fn abstract_expression(&mut self, expression: TreeId) -> Option<cor::ExpressionId> {
        todo!()
    }

    fn unwrap_name_tree(&mut self, name_tree: TreeId) -> Option<String> {
        let name_tree = self.module.trees.get(name_tree);
        debug_assert!(matches!(
            name_tree.kind,
            TreeKind::Name | TreeKind::TypeName
        ));

        let mut cursor = ChildrenCursor::new(&name_tree.children, self.module);
        match cursor.expect_token(TokenKind::Identifier) {
            Ok(token) => Some(self.module.text_of(token).to_string()),
            Err(e) => {
                self.errors.push(e);
                None
            }
        }
    }
}

struct ChildrenCursor<'src, 'c> {
    module: &'src cst::Module<'src>,
    children: &'c [Child],
    position: usize,
}

impl<'src, 'c> ChildrenCursor<'src, 'c> {
    pub fn new(children: &'c [Child], module: &'src cst::Module<'src>) -> Self {
        Self {
            module,
            children,
            position: 0,
        }
    }

    /// Next meaningful child must be a tree of exactly `expected` kind.
    /// Always consumes the peeked child, matched or not.
    pub fn expect_tree(&mut self, expected_kind: TreeKind) -> Result<TreeId, SyntaxError> {
        let expected = ExpectedChild::Tree(expected_kind);
        let child = self.peek_first_meaningful_child();
        self.advance();
        match child {
            Some(Child::Tree(tree_id)) => {
                let tree_id = *tree_id;

                if self.module.trees.get(tree_id).kind == expected_kind {
                    return Ok(tree_id);
                }

                Err(SyntaxError::UnexpectedChild {
                    expected,
                    found: self.found_child_unwrapping_invalid(tree_id),
                    span: self.module.span_of(tree_id),
                })
            }
            Some(Child::Token(token_id)) => {
                let token = self.module.tokens.get(*token_id);
                Err(SyntaxError::UnexpectedChild {
                    expected,
                    found: FoundChild::Token(token.kind),
                    span: Some(token.span),
                })
            }
            None => Err(SyntaxError::UnexpectedChild {
                expected,
                found: FoundChild::Nothing,
                span: None,
            }),
        }
    }

    fn found_child_unwrapping_invalid(&self, tree_id: TreeId) -> FoundChild {
        let tree = self.module.trees.get(tree_id);
        if tree.kind != TreeKind::Invalid {
            return FoundChild::Tree(tree.kind);
        }
        match tree.children.first() {
            Some(Child::Token(token_id)) => {
                FoundChild::Token(self.module.tokens.get(*token_id).kind)
            }
            _ => FoundChild::Nothing,
        }
    }

    /// Next meaningful child must be a token of exactly `expected` kind.
    /// Consumes it only on a match; on a mismatch the cursor is left exactly where it was.
    pub fn expect_token(&mut self, expected_kind: TokenKind) -> Result<TokenId, SyntaxError> {
        let expected = ExpectedChild::Token(expected_kind);
        let child = self.peek_first_meaningful_child();
        match child {
            Some(Child::Tree(tree_id)) => {
                let tree_id = *tree_id;
                Err(SyntaxError::UnexpectedChild {
                    expected,
                    found: self.found_child_unwrapping_invalid(tree_id),
                    span: self.module.span_of(tree_id),
                })
            }
            Some(Child::Token(token_id)) => {
                let token = self.module.tokens.get(*token_id);

                if token.kind == expected_kind {
                    self.advance();
                    return Ok(*token_id);
                }

                Err(SyntaxError::UnexpectedChild {
                    expected,
                    found: FoundChild::Token(token.kind),
                    span: Some(token.span),
                })
            }
            None => Err(SyntaxError::UnexpectedChild {
                expected,
                found: FoundChild::Nothing,
                span: None,
            }),
        }
    }

    /// Next meaningful child must be *some* tree.
    /// Always consumes the peeked child, matched or not.
    pub fn next_tree(&mut self) -> Result<TreeId, SyntaxError> {
        let expected = ExpectedChild::Expression;
        let child = self.peek_first_meaningful_child();
        self.advance();
        match child {
            Some(Child::Tree(tree_id)) => Ok(*tree_id),
            Some(Child::Token(token_id)) => {
                let token = self.module.tokens.get(*token_id);
                Err(SyntaxError::UnexpectedChild {
                    expected,
                    found: FoundChild::Token(token.kind),
                    span: Some(token.span),
                })
            }
            None => Err(SyntaxError::UnexpectedChild {
                expected,
                found: FoundChild::Nothing,
                span: None,
            }),
        }
    }

    pub fn has_next(&mut self) -> bool {
        self.peek_first_meaningful_child().is_some()
    }

    /// Skip trivia tokens and return first meaningful child without consuming it.
    fn peek_first_meaningful_child(&mut self) -> Option<&'c Child> {
        while self.in_bounds() && !self.children[self.position].is_meaningful(&self.module.tokens) {
            self.advance();
        }
        self.children.get(self.position)
    }

    fn advance(&mut self) {
        if self.in_bounds() {
            self.position += 1;
        }
    }

    fn in_bounds(&self) -> bool {
        self.position < self.children.len()
    }
}
