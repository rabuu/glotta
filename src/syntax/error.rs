use std::fmt;

use miette::Diagnostic;
use thiserror::Error;

use crate::syntax::cst::TreeKind;
use crate::syntax::token::TokenKind;
use crate::util::span::Span;

#[derive(Debug, Error, Diagnostic)]
pub enum SyntaxError {
    #[error("Expected {expected} but found {found}.")]
    UnexpectedChild {
        expected: ExpectedChild,
        found: FoundChild,
        #[label]
        span: Option<Span>,
    },

    #[error("Invalid integer literal `{text}`.")]
    InvalidIntegerLiteral {
        text: String,
        #[label]
        span: Span,
    },

    #[error("Unknown builtin operator `#{name}`.")]
    UnknownBuiltinOperator {
        name: String,
        #[label]
        span: Span,
    },
}

#[derive(Debug)]
pub enum ExpectedChild {
    Tree(TreeKind),
    Token(TokenKind),
    Expression,
}

impl fmt::Display for ExpectedChild {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExpectedChild::Tree(tree) => write!(f, "{tree}"),
            ExpectedChild::Token(token) => write!(f, "{token}"),
            ExpectedChild::Expression => write!(f, "an expression"),
        }
    }
}

#[derive(Debug)]
pub enum FoundChild {
    Tree(TreeKind),
    Token(TokenKind),
    Nothing,
}

impl fmt::Display for FoundChild {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FoundChild::Tree(tree) => write!(f, "{tree}"),
            FoundChild::Token(token) => write!(f, "{token}"),
            FoundChild::Nothing => write!(f, "nothing"),
        }
    }
}
