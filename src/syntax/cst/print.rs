use std::fmt::Write;

use crate::syntax::cst::{Child, Module, Tree, TreeId};
use crate::syntax::token::TokenId;
use crate::util::printer::Printer;

impl Module<'_> {
    pub fn pretty_print(&self) -> String {
        let mut printer = Printer::new(2);
        self.print_tree(&mut printer, self.root);
        printer.finish()
    }

    fn print_tree(&self, p: &mut Printer, id: TreeId) {
        let Tree { kind, children } = self.trees.get(id);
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
        let token = self.tokens.get(id);
        let text = &self.source[token.span.inner];
        write!(p, "{} {text:?}", token.kind).unwrap();
    }
}
