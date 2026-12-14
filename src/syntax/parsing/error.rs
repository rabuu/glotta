use miette::Diagnostic;
use thiserror::Error;

use crate::syntax::cst::TreeKind;
use crate::syntax::token::TokenKind;
use crate::util::span::Span;

#[derive(Debug, Error, Diagnostic)]
#[error("Expected {expected} but found {found}.")]
pub struct ParsingError {
    pub expected: ExpectedInput,
    pub found: TokenKind,
    #[label]
    pub span: Span,
}

#[derive(Debug)]
pub enum ExpectedInput {
    Token(TokenKind),
    Tree(TreeKind),
    Item,
    Expression,
    CommaOrEnd,
}

impl std::fmt::Display for ExpectedInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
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
