use crate::cor;
use crate::syntax::cst::{self, Child, TreeId, TreeKind};
use crate::syntax::error::{ExpectedChild, FoundChild, SyntaxError};
use crate::syntax::token::{TokenId, TokenKind};
use crate::util::arena::TotalMapPushBuilder;
use crate::util::span::Span;

pub fn abstract_module<'src>(module: &cst::Module<'src>) -> (cor::Program, Vec<SyntaxError>) {
    ModuleAbstractor::new(module).run()
}

struct ModuleAbstractor<'a, 'src> {
    module: &'a cst::Module<'src>,
    functions: cor::FunctionArena,
    function_sources: TotalMapPushBuilder<cor::FunctionId, cor::FunctionSourceMap>,
    errors: Vec<SyntaxError>,
}

impl<'a, 'src> ModuleAbstractor<'a, 'src> {
    pub fn new(module: &'a cst::Module<'src>) -> Self {
        Self {
            module,
            functions: cor::FunctionArena::new(),
            function_sources: TotalMapPushBuilder::new(),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (cor::Program, Vec<SyntaxError>) {
        self.abstract_module();

        let Self {
            module: _,
            functions,
            function_sources,
            errors,
        } = self;

        let source_map = cor::SourceMap {
            functions: function_sources.build(),
        };

        let program = cor::Program {
            source_map,
            functions,
        };

        (program, errors)
    }

    fn abstract_module(&mut self) {
        let root_id = self.module.root;
        let root = self.module.trees.get(root_id);

        if root.kind != TreeKind::Module {
            self.errors.push(SyntaxError::UnexpectedChild {
                expected: ExpectedChild::Tree(TreeKind::Module),
                found: FoundChild::Tree(root.kind),
                span: self.module.tree_span(root_id),
            });
            return;
        }

        let mut cursor = ChildrenCursor::new(&root.children, &self.module);
        while cursor.has_next() {
            match cursor.expect_tree(TreeKind::Function) {
                Ok(function) => {
                    if let Err(e) = cursor.expect_token(TokenKind::Semicolon) {
                        self.errors.push(e);
                    }
                    match FunctionAbstractor::new(self.module, function).run() {
                        Ok((function, function_source_map)) => {
                            let id = self.functions.push(function);
                            self.function_sources.push(id, function_source_map);
                        }
                        Err(mut errs) => self.errors.append(&mut errs),
                    }
                }
                Err(err) => self.errors.push(err),
            }
        }
    }
}

struct FunctionAbstractor<'a, 'src> {
    module: &'a cst::Module<'src>,
    function_tree: TreeId,
    name: Option<String>,
    name_tree: Option<TreeId>,
    binding_names: cor::BindingNameArena,
    bound_names: cor::BoundNameArena,
    expressions: cor::ExpressionArena,
    binding_name_sources: TotalMapPushBuilder<cor::BindingNameId, Span>,
    bound_name_sources: TotalMapPushBuilder<cor::BoundNameId, Span>,
    expression_sources: TotalMapPushBuilder<cor::ExpressionId, Span>,
    parameters: Vec<cor::BindingNameId>,
    body: Option<cor::ExpressionId>,
    errors: Vec<SyntaxError>,
}

impl<'a, 'src> FunctionAbstractor<'a, 'src> {
    pub fn new(module: &'a cst::Module<'src>, function_tree: TreeId) -> Self {
        Self {
            module,
            function_tree,
            name: None,
            name_tree: None,
            binding_names: cor::BindingNameArena::new(),
            bound_names: cor::BoundNameArena::new(),
            expressions: cor::ExpressionArena::new(),
            binding_name_sources: TotalMapPushBuilder::new(),
            bound_name_sources: TotalMapPushBuilder::new(),
            expression_sources: TotalMapPushBuilder::new(),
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

        let function_span = self.expect_span(self.function_tree);
        let name_span = self.expect_span(self.name_tree.expect("no errors means name was found"));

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
                function: function_span,
                name: name_span,
                binding_names: self.binding_name_sources.build(),
                bound_names: self.bound_name_sources.build(),
                expressions: self.expression_sources.build(),
            },
        ))
    }

    fn expect_span(&self, tree: TreeId) -> Span {
        self.module
            .tree_span(tree)
            .expect("successfully abstracted tree is non-empty")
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
        let tree = self.module.trees.get(parameter_list);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        if let Err(e) = cursor.expect_token(TokenKind::ParenL) {
            self.errors.push(e);
        }

        while !cursor.at_token(TokenKind::ParenR) && cursor.has_next() {
            match cursor.expect_tree(TreeKind::Parameter) {
                Ok(parameter) => self.abstract_parameter(parameter),
                Err(e) => self.errors.push(e),
            }
        }

        if let Err(e) = cursor.expect_token(TokenKind::ParenR) {
            self.errors.push(e);
        }
    }

    fn abstract_parameter(&mut self, parameter: TreeId) {
        let tree = self.module.trees.get(parameter);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        let name_tree = match cursor.expect_tree(TreeKind::Name) {
            Ok(name_tree) => Some(name_tree),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        if let Err(e) = cursor.expect_token(TokenKind::Colon) {
            self.errors.push(e);
        }

        if let Err(e) = cursor.expect_tree(TreeKind::TypeExpression) {
            self.errors.push(e);
        }

        if cursor.has_next()
            && let Err(e) = cursor.expect_token(TokenKind::Comma)
        {
            self.errors.push(e);
        }

        if let Some(name_tree) = name_tree
            && let Some(name) = self.unwrap_name_tree(name_tree)
        {
            let id = self.binding_names.push(cor::BindingName { name });
            self.parameters.push(id);
            let span = self.expect_span(name_tree);
            self.binding_name_sources.push(id, span);
        }
    }

    fn abstract_expression(&mut self, expression_tree: TreeId) -> Option<cor::ExpressionId> {
        let tree = self.module.trees.get(expression_tree);

        let expression = match tree.kind {
            TreeKind::IntegerLiteral => self.abstract_integer_literal(expression_tree)?,
            TreeKind::Name => self.abstract_name_expression(expression_tree)?,
            TreeKind::LocalBinding => self.abstract_local_binding(expression_tree)?,
            TreeKind::Assignment => self.abstract_assignment(expression_tree)?,
            TreeKind::BuiltinCall => self.abstract_builtin_call(expression_tree)?,
            TreeKind::FunctionCall => self.abstract_function_call(expression_tree)?,
            TreeKind::Conditional => self.abstract_conditional(expression_tree)?,
            TreeKind::Block => self.abstract_block(expression_tree)?,
            TreeKind::Loop => self.abstract_loop(expression_tree)?,
            TreeKind::Break => cor::Expression::Break,
            TreeKind::Continue => cor::Expression::Continue,
            _ => {
                self.errors.push(SyntaxError::UnexpectedChild {
                    expected: ExpectedChild::Expression,
                    found: found_child(self.module, expression_tree),
                    span: self.module.tree_span(expression_tree),
                });
                return None;
            }
        };

        let id = self.expressions.push(expression);
        let span = self.expect_span(expression_tree);
        self.expression_sources.push(id, span);

        Some(id)
    }

    fn abstract_integer_literal(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        let token = cursor.expect_token(TokenKind::IntegerLiteral);
        let token = match token {
            Ok(token) => token,
            Err(e) => {
                self.errors.push(e);
                return None;
            }
        };

        let text = self.module.text_of(token);
        let digits: String = text.chars().filter(|c| *c != '_').collect();
        match digits.parse::<i64>() {
            Ok(value) => Some(cor::Expression::IntegerLiteral(value)),
            Err(_) => {
                self.errors.push(SyntaxError::InvalidIntegerLiteral {
                    text: text.to_string(),
                    span: self.module.tokens.get(token).span,
                });
                None
            }
        }
    }

    fn abstract_name_expression(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let name = self.unwrap_name_tree(expression)?;

        let id = self.bound_names.push(cor::BoundName { name });
        let span = self.expect_span(expression);
        self.bound_name_sources.push(id, span);

        Some(cor::Expression::Name(id))
    }

    fn abstract_local_binding(&mut self, expression_tree: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression_tree);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        if let Err(e) = cursor.expect_token(TokenKind::Let) {
            self.errors.push(e);
        }

        let name_tree = match cursor.expect_tree(TreeKind::Name) {
            Ok(name_tree) => Some(name_tree),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        if let Err(e) = cursor.expect_token(TokenKind::Equals) {
            self.errors.push(e);
        }

        let initializer = match cursor.next_tree() {
            Ok(initializer) => self.abstract_expression(initializer),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        let name_tree = name_tree?;
        let name = self.unwrap_name_tree(name_tree)?;
        let initializer = initializer?;

        let id = self.binding_names.push(cor::BindingName { name });
        let span = self.expect_span(name_tree);
        self.binding_name_sources.push(id, span);

        Some(cor::Expression::LocalBinding {
            name: id,
            initializer,
        })
    }

    fn abstract_assignment(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        if let Err(e) = cursor.expect_token(TokenKind::Set) {
            self.errors.push(e);
        }

        let lhs = match cursor.next_tree() {
            Ok(lhs) => self.abstract_expression(lhs),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        if let Err(e) = cursor.expect_token(TokenKind::Equals) {
            self.errors.push(e);
        }

        let rhs = match cursor.next_tree() {
            Ok(rhs) => self.abstract_expression(rhs),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        Some(cor::Expression::Assignment {
            lhs: lhs?,
            rhs: rhs?,
        })
    }

    fn abstract_builtin_call(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        if let Err(e) = cursor.expect_token(TokenKind::Hash) {
            self.errors.push(e);
        }

        let operator = match cursor.expect_token(TokenKind::Identifier) {
            Ok(token) => {
                let name = self.module.text_of(token);
                match name.parse::<cor::BuiltinOperator>() {
                    Ok(operator) => Some(operator),
                    Err(()) => {
                        self.errors.push(SyntaxError::UnknownBuiltinOperator {
                            name: name.to_string(),
                            span: self.module.tokens.get(token).span,
                        });
                        None
                    }
                }
            }
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        let arguments = match cursor.expect_tree(TreeKind::ArgumentList) {
            Ok(argument_list) => Some(self.abstract_argument_list(argument_list)),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        Some(cor::Expression::BuiltinCall {
            operator: operator?,
            arguments: arguments?,
        })
    }

    fn abstract_function_call(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        let name = match cursor.expect_tree(TreeKind::Name) {
            Ok(name_tree) => self.unwrap_name_tree(name_tree).map(|name| {
                let id = self.bound_names.push(cor::BoundName { name });
                let span = self.expect_span(name_tree);
                self.bound_name_sources.push(id, span);
                id
            }),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        let arguments = match cursor.expect_tree(TreeKind::ArgumentList) {
            Ok(argument_list) => Some(self.abstract_argument_list(argument_list)),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        Some(cor::Expression::FunctionCall {
            name: name?,
            arguments: arguments?,
        })
    }

    fn abstract_argument_list(&mut self, argument_list: TreeId) -> Vec<cor::ExpressionId> {
        let tree = self.module.trees.get(argument_list);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        if let Err(e) = cursor.expect_token(TokenKind::ParenL) {
            self.errors.push(e);
        }

        let mut argument_trees = Vec::new();
        while !cursor.at_token(TokenKind::ParenR) && cursor.has_next() {
            match cursor.next_tree() {
                Ok(argument) => argument_trees.push(argument),
                Err(e) => self.errors.push(e),
            }

            if !cursor.at_token(TokenKind::ParenR)
                && let Err(e) = cursor.expect_token(TokenKind::Comma)
            {
                self.errors.push(e);
            }
        }

        if let Err(e) = cursor.expect_token(TokenKind::ParenR) {
            self.errors.push(e);
        }

        argument_trees
            .into_iter()
            .filter_map(|tree| self.abstract_expression(tree))
            .collect()
    }

    fn abstract_conditional(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        if let Err(e) = cursor.expect_token(TokenKind::If) {
            self.errors.push(e);
        }

        let condition = match cursor.next_tree() {
            Ok(condition) => self.abstract_expression(condition),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        if let Err(e) = cursor.expect_token(TokenKind::Then) {
            self.errors.push(e);
        }

        let then_branch = match cursor.next_tree() {
            Ok(then_branch) => self.abstract_expression(then_branch),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        if let Err(e) = cursor.expect_token(TokenKind::Else) {
            self.errors.push(e);
        }

        let else_branch = match cursor.next_tree() {
            Ok(else_branch) => self.abstract_expression(else_branch),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        Some(cor::Expression::Conditional {
            condition: condition?,
            then_branch: then_branch?,
            else_branch: else_branch?,
        })
    }

    fn abstract_block(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        if let Err(e) = cursor.expect_token(TokenKind::CurlyL) {
            self.errors.push(e);
        }

        let mut expression_trees = Vec::new();
        while !cursor.at_token(TokenKind::CurlyR) && cursor.has_next() {
            match cursor.next_tree() {
                Ok(expr) => expression_trees.push(expr),
                Err(e) => self.errors.push(e),
            }

            if cursor.at_token(TokenKind::CurlyR) {
                break;
            }

            if let Err(e) = cursor.expect_token(TokenKind::Semicolon) {
                self.errors.push(e);
            }
        }

        if let Err(e) = cursor.expect_token(TokenKind::CurlyR) {
            self.errors.push(e);
        }

        let mut expression_ids: Vec<cor::ExpressionId> = expression_trees
            .into_iter()
            .filter_map(|tree| self.abstract_expression(tree))
            .collect();

        let final_expression = match expression_ids.pop() {
            Some(id) => id,
            None => {
                self.errors.push(SyntaxError::UnexpectedChild {
                    expected: ExpectedChild::Expression,
                    found: FoundChild::Nothing,
                    span: self.module.tree_span(expression),
                });
                return None;
            }
        };

        Some(cor::Expression::Block {
            statements: expression_ids,
            final_expression,
        })
    }

    fn abstract_loop(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        if let Err(e) = cursor.expect_token(TokenKind::Loop) {
            self.errors.push(e);
        }

        let body = match cursor.next_tree() {
            Ok(body) => self.abstract_expression(body),
            Err(e) => {
                self.errors.push(e);
                None
            }
        };

        Some(cor::Expression::Loop { body: body? })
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
                    found: found_child(self.module, tree_id),
                    span: self.module.tree_span(tree_id),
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
                    found: found_child(self.module, tree_id),
                    span: self.module.tree_span(tree_id),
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

    /// Check whether the next meaningful child is a token of `kind`, without consuming it.
    pub fn at_token(&mut self, kind: TokenKind) -> bool {
        matches!(
            self.peek_first_meaningful_child(),
            Some(Child::Token(token_id)) if self.module.tokens.get(*token_id).kind == kind
        )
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

/// Convert [TreeId] to [FoundChild], unwrapping invalid nodes.
fn found_child(module: &cst::Module, tree_id: TreeId) -> FoundChild {
    let tree = module.trees.get(tree_id);

    if tree.kind == TreeKind::Invalid {
        return match tree.children.first() {
            Some(Child::Token(token_id)) => {
                let token = module.tokens.get(*token_id);
                FoundChild::Token(token.kind)
            }
            _ => FoundChild::Nothing,
        };
    }

    FoundChild::Tree(tree.kind)
}
