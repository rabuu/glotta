use std::fmt::Write;

use crate::syntax::cst::{Child, Module, Tree, TreeId};
use crate::syntax::token::TokenId;
use crate::util::printer::Printer;

impl<'src> Module<'src> {
    pub fn pretty_printer(&self) -> PrettyPrinter<'_, 'src> {
        PrettyPrinter::new(self)
    }
}

pub struct PrettyPrinter<'a, 'src> {
    module: &'a Module<'src>,
    indent_width: usize,
}

impl<'a, 'src> PrettyPrinter<'a, 'src> {
    pub fn new(module: &'a Module<'src>) -> Self {
        Self {
            module,
            indent_width: 2,
        }
    }

    pub fn indent_width(mut self, width: usize) -> Self {
        self.indent_width = width;
        self
    }

    pub fn print(self) -> String {
        let mut printer = Printer::new(self.indent_width);
        self.print_tree(&mut printer, self.module.root);
        printer.finish()
    }

    fn print_tree(&self, p: &mut Printer, id: TreeId) {
        let Tree { kind, children } = self.module.trees.get(id);
        write!(p, "[{kind}]").unwrap();

        if children.is_empty() {
            return;
        }

        p.indented(|p| {
            for child in children {
                p.newline();
                match child {
                    Child::Token(id) => self.print_token(p, *id),
                    Child::Tree(id) => self.print_tree(p, *id),
                }
            }
        });
    }

    fn print_token(&self, p: &mut Printer, id: TokenId) {
        let token = self.module.tokens.get(id);
        let text = &self.module.source[token.span.inner];
        write!(p, "{} {text:?}", token.kind).unwrap();
    }
}
