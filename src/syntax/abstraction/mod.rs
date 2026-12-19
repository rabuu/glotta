mod body;
mod cursor;
mod function;

use crate::cor;
use crate::syntax::cst::{self, TreeKind};
use crate::syntax::error::{ExpectedChild, FoundChild, SyntaxError};
use crate::syntax::token::TokenKind;
use crate::util::arena::TotalMapPushBuilder;
use crate::util::result::ReportExt;

use cursor::ChildrenCursor;
use function::{FunctionAbstractor, FunctionParts};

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
