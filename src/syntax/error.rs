use std::fmt;

use miette::Diagnostic;
use thiserror::Error;

use crate::syntax::cst::TreeKind;
use crate::syntax::token::TokenKind;
use crate::util::Span;

#[derive(Debug, Error, Diagnostic)]
pub enum SyntaxError {
    #[error("Expected {expected} but found {found}.")]
    Unexpected {
        expected: ExpectedInput,
        found: TokenKind,
        #[label]
        span: Span,
    },
}

#[derive(Debug)]
pub enum ExpectedInput {
    Token(TokenKind),
    Tree(TreeKind),
    Item,
    Expression,
    CommaOrEnd,
}

impl fmt::Display for ExpectedInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExpectedInput::Token(TokenKind::Invalid) => write!(f, "invalid character"),
            ExpectedInput::Token(token) => write!(f, "{token}"),
            ExpectedInput::Tree(tree) => write!(f, "{tree}"),
            ExpectedInput::Item => write!(f, "a top-level item"),
            ExpectedInput::Expression => write!(f, "an expression"),
            ExpectedInput::CommaOrEnd => write!(f, "comma or end of list"),
        }
    }
}
