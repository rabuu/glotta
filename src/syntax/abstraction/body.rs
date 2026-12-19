use crate::cor;
use crate::syntax::abstraction::cursor::{
    ChildrenCursor, expect_span, found_child, unwrap_name_tree,
};
use crate::syntax::cst::{self, TreeId, TreeKind};
use crate::syntax::error::{ExpectedChild, FoundChild, SyntaxError};
use crate::syntax::token::TokenKind;
use crate::util::arena::TotalMapPushBuilder;
use crate::util::result::ReportExt;
use crate::util::span::Span;

/// Abstracts the expressions of a single body.
pub struct BodyAbstractor<'a, 'src> {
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
