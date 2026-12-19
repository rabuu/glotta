use crate::cor;
use crate::syntax::cst::{self, Child, TreeId, TreeKind};
use crate::syntax::error::{ExpectedChild, FoundChild, SyntaxError};
use crate::syntax::token::{TokenId, TokenKind};
use crate::util::arena::TotalMapPushBuilder;
use crate::util::result::{ExtendErrorsExt, ReportExt};
use crate::util::span::Span;

pub fn abstract_module<'src>(module: &cst::Module<'src>) -> (cor::Program, Vec<SyntaxError>) {
    ModuleAbstractor::new(module).run()
}

struct ModuleAbstractor<'a, 'src> {
    module: &'a cst::Module<'src>,
    bodies: cor::BodyArena,
    body_sources: TotalMapPushBuilder<cor::BodyId, cor::BodySourceMap>,
    functions: cor::FunctionArena,
    function_sources: TotalMapPushBuilder<cor::FunctionId, cor::FunctionSourceMap>,
    errors: Vec<SyntaxError>,
}

impl<'a, 'src> ModuleAbstractor<'a, 'src> {
    pub fn new(module: &'a cst::Module<'src>) -> Self {
        Self {
            module,
            bodies: cor::BodyArena::new(),
            body_sources: TotalMapPushBuilder::new(),
            functions: cor::FunctionArena::new(),
            function_sources: TotalMapPushBuilder::new(),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (cor::Program, Vec<SyntaxError>) {
        self.abstract_module();

        let Self {
            module: _,
            bodies,
            body_sources,
            functions,
            function_sources,
            errors,
        } = self;

        let source_map = cor::SourceMap {
            bodies: body_sources.build(),
            functions: function_sources.build(),
        };

        let program = cor::Program {
            source_map,
            bodies,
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

        let mut cursor = ChildrenCursor::new(&root.children, self.module);
        while cursor.has_next() {
            let Some(function) = cursor
                .expect_tree(TreeKind::Function)
                .ok_or_report(&mut self.errors)
            else {
                continue;
            };

            cursor
                .expect_token(TokenKind::Semicolon)
                .ok_or_report(&mut self.errors);

            match FunctionAbstractor::new(self.module).run(function) {
                Ok(parts) => self.add_function(parts),
                Err(mut errors) => self.errors.append(&mut errors),
            }
        }
    }

    /// Add a function and its body to the program.
    fn add_function(&mut self, parts: FunctionParts) {
        let body_id = self.bodies.push(parts.body);
        self.body_sources.push(body_id, parts.body_source_map);

        let function_id = self.functions.push(cor::Function {
            name: parts.name,
            parameters: parts.parameters,
            body: body_id,
        });
        self.function_sources.push(function_id, parts.source_map);
    }
}

/// Everything needed to add a function and its body to the program.
struct FunctionParts {
    name: String,
    parameters: Vec<cor::BindingNameId>,
    body: cor::Body,
    body_source_map: cor::BodySourceMap,
    source_map: cor::FunctionSourceMap,
}

/// The relevant subtrees of a [TreeKind::Function] tree.
struct FunctionTrees {
    /// The [TreeKind::Name] tree of the function name.
    name: TreeId,
    /// The [TreeKind::Name] trees of the parameter names.
    parameters: Vec<TreeId>,
    /// The body expression tree.
    body: TreeId,
}

/// Abstracts a single function, collecting all its errors.
struct FunctionAbstractor<'a, 'src> {
    module: &'a cst::Module<'src>,
    errors: Vec<SyntaxError>,
}

impl<'a, 'src> FunctionAbstractor<'a, 'src> {
    pub fn new(module: &'a cst::Module<'src>) -> Self {
        Self {
            module,
            errors: Vec::new(),
        }
    }

    /// Abstract a [TreeKind::Function] tree.
    ///
    /// Fails with *all* reported errors if there was any.
    pub fn run(mut self, function_tree: TreeId) -> Result<FunctionParts, Vec<SyntaxError>> {
        let parts = self.abstract_function(function_tree);

        match parts {
            Some(parts) if self.errors.is_empty() => Ok(parts),
            _ => {
                debug_assert!(!self.errors.is_empty(), "`None` implies a reported error");
                Err(self.errors)
            }
        }
    }

    /// Recoverable errors are reported while abstraction continues.
    fn abstract_function(&mut self, function_tree: TreeId) -> Option<FunctionParts> {
        let trees = self.function_trees(function_tree)?;
        let name = unwrap_name_tree(self.module, trees.name, &mut self.errors)?;

        let mut body = BodyAbstractor::new(self.module);
        let parameters = trees
            .parameters
            .iter()
            .filter_map(|&parameter| body.add_binding_name(parameter))
            .collect();
        let (body, body_source_map) = body.run(trees.body).ok_or_extend(&mut self.errors)?;

        Some(FunctionParts {
            name,
            parameters,
            body,
            body_source_map,
            source_map: cor::FunctionSourceMap {
                full: expect_span(self.module, function_tree),
                name: expect_span(self.module, trees.name),
            },
        })
    }

    /// Walk `let NAME : (PARAMETERS) -> TYPE = BODY`, reporting structural errors.
    ///
    /// Returns `None` if the name or the body tree is missing.
    fn function_trees(&mut self, function_tree: TreeId) -> Option<FunctionTrees> {
        let function = self.module.trees.get(function_tree);
        let mut cursor = ChildrenCursor::new(&function.children, self.module);

        cursor
            .expect_token(TokenKind::Let)
            .ok_or_report(&mut self.errors);

        let name = cursor
            .expect_tree(TreeKind::Name)
            .ok_or_report(&mut self.errors);

        cursor
            .expect_token(TokenKind::Colon)
            .ok_or_report(&mut self.errors);

        let parameters = cursor
            .expect_tree(TreeKind::ParameterList)
            .ok_or_report(&mut self.errors)
            .map(|parameter_list| self.parameter_trees(parameter_list))
            .unwrap_or_default();

        cursor
            .expect_token(TokenKind::Arrow)
            .ok_or_report(&mut self.errors);

        cursor
            .expect_tree(TreeKind::TypeExpression)
            .ok_or_report(&mut self.errors);

        cursor
            .expect_token(TokenKind::Equals)
            .ok_or_report(&mut self.errors);

        let body = cursor.next_tree().ok_or_report(&mut self.errors);

        Some(FunctionTrees {
            name: name?,
            parameters,
            body: body?,
        })
    }

    /// Walk `(NAME: TYPE, ...)` and return the parameter [TreeKind::Name] trees.
    fn parameter_trees(&mut self, parameter_list: TreeId) -> Vec<TreeId> {
        let tree = self.module.trees.get(parameter_list);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        cursor
            .expect_token(TokenKind::ParenL)
            .ok_or_report(&mut self.errors);

        let mut names = Vec::new();
        while !cursor.at_token(TokenKind::ParenR) && cursor.has_next() {
            if let Some(parameter) = cursor
                .expect_tree(TreeKind::Parameter)
                .ok_or_report(&mut self.errors)
                && let Some(name) = self.parameter_name_tree(parameter)
            {
                names.push(name);
            }
        }

        cursor
            .expect_token(TokenKind::ParenR)
            .ok_or_report(&mut self.errors);

        names
    }

    /// Walk `NAME: TYPE ,?` and return the [TreeKind::Name] tree.
    fn parameter_name_tree(&mut self, parameter: TreeId) -> Option<TreeId> {
        let tree = self.module.trees.get(parameter);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        let name = cursor
            .expect_tree(TreeKind::Name)
            .ok_or_report(&mut self.errors);

        cursor
            .expect_token(TokenKind::Colon)
            .ok_or_report(&mut self.errors);

        cursor
            .expect_tree(TreeKind::TypeExpression)
            .ok_or_report(&mut self.errors);

        if cursor.has_next() {
            cursor
                .expect_token(TokenKind::Comma)
                .ok_or_report(&mut self.errors);
        }

        name
    }
}

/// Abstracts the expressions of a single body.
struct BodyAbstractor<'a, 'src> {
    module: &'a cst::Module<'src>,
    binding_names: cor::BindingNameArena,
    binding_name_sources: TotalMapPushBuilder<cor::BindingNameId, Span>,
    bound_names: cor::BoundNameArena,
    bound_name_sources: TotalMapPushBuilder<cor::BoundNameId, Span>,
    expressions: cor::ExpressionArena,
    expression_sources: TotalMapPushBuilder<cor::ExpressionId, Span>,
    errors: Vec<SyntaxError>,
}

impl<'a, 'src> BodyAbstractor<'a, 'src> {
    pub fn new(module: &'a cst::Module<'src>) -> Self {
        Self {
            module,
            binding_names: cor::BindingNameArena::new(),
            binding_name_sources: TotalMapPushBuilder::new(),
            bound_names: cor::BoundNameArena::new(),
            bound_name_sources: TotalMapPushBuilder::new(),
            expressions: cor::ExpressionArena::new(),
            expression_sources: TotalMapPushBuilder::new(),
            errors: Vec::new(),
        }
    }

    /// Allocate a binding occurrence of a name.
    ///
    /// `name_tree` must be a [TreeKind::Name] tree.
    pub fn add_binding_name(&mut self, name_tree: TreeId) -> Option<cor::BindingNameId> {
        let name = unwrap_name_tree(self.module, name_tree, &mut self.errors)?;

        let id = self.binding_names.push(cor::BindingName { name });
        let span = expect_span(self.module, name_tree);
        self.binding_name_sources.push(id, span);

        Some(id)
    }

    /// Allocate a bound occurrence of a name.
    ///
    /// `name_tree` must be a [TreeKind::Name] tree.
    fn add_bound_name(&mut self, name_tree: TreeId) -> Option<cor::BoundNameId> {
        let name = unwrap_name_tree(self.module, name_tree, &mut self.errors)?;

        let id = self.bound_names.push(cor::BoundName { name });
        let span = expect_span(self.module, name_tree);
        self.bound_name_sources.push(id, span);

        Some(id)
    }

    /// Abstract the root expression and build the body.
    ///
    /// Fails with *all* reported errors if there was any.
    pub fn run(
        mut self,
        root_tree: TreeId,
    ) -> Result<(cor::Body, cor::BodySourceMap), Vec<SyntaxError>> {
        let root = self.abstract_expression(root_tree);

        if !self.errors.is_empty() {
            return Err(self.errors);
        }

        let root = root.expect("no errors means root was abstracted");

        let body = cor::Body {
            binding_names: self.binding_names,
            bound_names: self.bound_names,
            expressions: self.expressions,
            root,
        };

        let source_map = cor::BodySourceMap {
            binding_names: self.binding_name_sources.build(),
            bound_names: self.bound_name_sources.build(),
            expressions: self.expression_sources.build(),
        };

        Ok((body, source_map))
    }

    /// Abstract the next child of `cursor`, which must be an expression tree.
    fn next_expression(&mut self, cursor: &mut ChildrenCursor) -> Option<cor::ExpressionId> {
        let tree = cursor.next_tree().ok_or_report(&mut self.errors)?;
        self.abstract_expression(tree)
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
        let span = expect_span(self.module, expression_tree);
        self.expression_sources.push(id, span);

        Some(id)
    }

    fn abstract_integer_literal(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        let token = cursor
            .expect_token(TokenKind::IntegerLiteral)
            .ok_or_report(&mut self.errors)?;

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
        let id = self.add_bound_name(expression)?;
        Some(cor::Expression::Name(id))
    }

    fn abstract_local_binding(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        cursor
            .expect_token(TokenKind::Let)
            .ok_or_report(&mut self.errors);

        let name_tree = cursor
            .expect_tree(TreeKind::Name)
            .ok_or_report(&mut self.errors);

        cursor
            .expect_token(TokenKind::Equals)
            .ok_or_report(&mut self.errors);

        let initializer = self.next_expression(&mut cursor);

        let name = self.add_binding_name(name_tree?);

        Some(cor::Expression::LocalBinding {
            name: name?,
            initializer: initializer?,
        })
    }

    fn abstract_assignment(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        cursor
            .expect_token(TokenKind::Set)
            .ok_or_report(&mut self.errors);

        let lhs = self.next_expression(&mut cursor);

        cursor
            .expect_token(TokenKind::Equals)
            .ok_or_report(&mut self.errors);

        let rhs = self.next_expression(&mut cursor);

        Some(cor::Expression::Assignment {
            lhs: lhs?,
            rhs: rhs?,
        })
    }

    fn abstract_builtin_call(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        cursor
            .expect_token(TokenKind::Hash)
            .ok_or_report(&mut self.errors);

        let operator = cursor
            .expect_token(TokenKind::Identifier)
            .ok_or_report(&mut self.errors)
            .and_then(|token| {
                let name = self.module.text_of(token);
                let operator = name.parse::<cor::BuiltinOperator>().map_err(|()| {
                    SyntaxError::UnknownBuiltinOperator {
                        name: name.to_string(),
                        span: self.module.tokens.get(token).span,
                    }
                });
                operator.ok_or_report(&mut self.errors)
            });

        let arguments = cursor
            .expect_tree(TreeKind::ArgumentList)
            .ok_or_report(&mut self.errors)
            .map(|argument_list| self.abstract_argument_list(argument_list));

        Some(cor::Expression::BuiltinCall {
            operator: operator?,
            arguments: arguments?,
        })
    }

    fn abstract_function_call(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        let name = cursor
            .expect_tree(TreeKind::Name)
            .ok_or_report(&mut self.errors)
            .and_then(|name_tree| self.add_bound_name(name_tree));

        let arguments = cursor
            .expect_tree(TreeKind::ArgumentList)
            .ok_or_report(&mut self.errors)
            .map(|argument_list| self.abstract_argument_list(argument_list));

        Some(cor::Expression::FunctionCall {
            name: name?,
            arguments: arguments?,
        })
    }

    fn abstract_argument_list(&mut self, argument_list: TreeId) -> Vec<cor::ExpressionId> {
        let tree = self.module.trees.get(argument_list);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        cursor
            .expect_token(TokenKind::ParenL)
            .ok_or_report(&mut self.errors);

        let mut argument_trees = Vec::new();
        while !cursor.at_token(TokenKind::ParenR) && cursor.has_next() {
            if let Some(argument) = cursor.next_tree().ok_or_report(&mut self.errors) {
                argument_trees.push(argument);
            }

            if !cursor.at_token(TokenKind::ParenR) {
                cursor
                    .expect_token(TokenKind::Comma)
                    .ok_or_report(&mut self.errors);
            }
        }

        cursor
            .expect_token(TokenKind::ParenR)
            .ok_or_report(&mut self.errors);

        argument_trees
            .into_iter()
            .filter_map(|tree| self.abstract_expression(tree))
            .collect()
    }

    fn abstract_conditional(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        cursor
            .expect_token(TokenKind::If)
            .ok_or_report(&mut self.errors);

        let condition = self.next_expression(&mut cursor);

        cursor
            .expect_token(TokenKind::Then)
            .ok_or_report(&mut self.errors);

        let then_branch = self.next_expression(&mut cursor);

        cursor
            .expect_token(TokenKind::Else)
            .ok_or_report(&mut self.errors);

        let else_branch = self.next_expression(&mut cursor);

        Some(cor::Expression::Conditional {
            condition: condition?,
            then_branch: then_branch?,
            else_branch: else_branch?,
        })
    }

    fn abstract_block(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        cursor
            .expect_token(TokenKind::CurlyL)
            .ok_or_report(&mut self.errors);

        let mut expression_trees = Vec::new();
        while !cursor.at_token(TokenKind::CurlyR) && cursor.has_next() {
            if let Some(expression) = cursor.next_tree().ok_or_report(&mut self.errors) {
                expression_trees.push(expression);
            }

            if cursor.at_token(TokenKind::CurlyR) {
                break;
            }

            cursor
                .expect_token(TokenKind::Semicolon)
                .ok_or_report(&mut self.errors);
        }

        cursor
            .expect_token(TokenKind::CurlyR)
            .ok_or_report(&mut self.errors);

        let mut expression_ids: Vec<cor::ExpressionId> = expression_trees
            .into_iter()
            .filter_map(|tree| self.abstract_expression(tree))
            .collect();

        let Some(final_expression) = expression_ids.pop() else {
            self.errors.push(SyntaxError::UnexpectedChild {
                expected: ExpectedChild::Expression,
                found: FoundChild::Nothing,
                span: self.module.tree_span(expression),
            });
            return None;
        };

        Some(cor::Expression::Block {
            statements: expression_ids,
            final_expression,
        })
    }

    fn abstract_loop(&mut self, expression: TreeId) -> Option<cor::Expression> {
        let tree = self.module.trees.get(expression);
        let mut cursor = ChildrenCursor::new(&tree.children, self.module);

        cursor
            .expect_token(TokenKind::Loop)
            .ok_or_report(&mut self.errors);
        let body = self.next_expression(&mut cursor);

        Some(cor::Expression::Loop { body: body? })
    }
}

struct ChildrenCursor<'a, 'src, 'c> {
    module: &'a cst::Module<'src>,
    children: &'c [Child],
    position: usize,
}

impl<'a, 'src, 'c> ChildrenCursor<'a, 'src, 'c> {
    pub fn new(children: &'c [Child], module: &'a cst::Module<'src>) -> Self {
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

/// Unwrap the identifier text of a [TreeKind::Name] or [TreeKind::TypeName].
///
/// Panics if the tree is of another kind.
fn unwrap_name_tree(
    module: &cst::Module<'_>,
    name_tree: TreeId,
    errors: &mut Vec<SyntaxError>,
) -> Option<String> {
    let name_tree = module.trees.get(name_tree);
    assert!(matches!(
        name_tree.kind,
        TreeKind::Name | TreeKind::TypeName
    ));

    ChildrenCursor::new(&name_tree.children, module)
        .expect_token(TokenKind::Identifier)
        .map(|token| module.text_of(token).to_string())
        .map_err(|e| errors.push(e))
        .ok()
}

/// The span of a tree that was successfully abstracted (and is thus non-empty).
fn expect_span(module: &cst::Module<'_>, tree: TreeId) -> Span {
    module
        .tree_span(tree)
        .expect("successfully abstracted tree is non-empty")
}
