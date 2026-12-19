use crate::cor;
use crate::syntax::abstraction::body::BodyAbstractor;
use crate::syntax::abstraction::cursor::{ChildrenCursor, expect_span, unwrap_name_tree};
use crate::syntax::cst::{self, TreeId, TreeKind};
use crate::syntax::error::SyntaxError;
use crate::syntax::token::TokenKind;
use crate::util::result::{ExtendErrorsExt, ReportExt};

/// Everything needed to add a function and its body to the program.
pub struct FunctionParts {
    pub name: String,
    pub parameters: Vec<cor::BindingNameId>,
    pub body: cor::Body,
    pub body_source_map: cor::BodySourceMap,
    pub source_map: cor::FunctionSourceMap,
}

/// The relevant subtrees of a [TreeKind::Function] tree.
pub struct FunctionTrees {
    /// The [TreeKind::Name] tree of the function name.
    name: TreeId,
    /// The [TreeKind::Name] trees of the parameter names.
    parameters: Vec<TreeId>,
    /// The body expression tree.
    body: TreeId,
}

/// Abstracts a single function, collecting all its errors.
pub struct FunctionAbstractor<'a, 'src> {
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
