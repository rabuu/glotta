use miette::Diagnostic;
use thiserror::Error;

use crate::util::span::Span;

#[derive(Debug, Error, Diagnostic)]
pub enum SemanticError {
    #[error("The function `{name}` is declared multiple times.")]
    DuplicateFunction {
        name: String,
        #[label]
        span: Option<Span>,
    },

    #[error("The parameter `{name}` is declared multiple times.")]
    DuplicateParameter {
        name: String,
        #[label]
        span: Option<Span>,
    },

    #[error("The name `{name}` is not bound.")]
    NameNotBound {
        name: String,
        #[label]
        span: Option<Span>,
    },

    #[error("The `break` expression is not enclosed by a loop.")]
    OrphanedBreak {
        #[label]
        span: Option<Span>,
    },

    #[error("The `continue` expression is not enclosed by a loop.")]
    OrphanedContinue {
        #[label]
        span: Option<Span>,
    },

    #[error("Expected {expected} arguments for builtin call, but got {got}.")]
    BuiltinArityMismatch {
        expected: usize,
        got: usize,
        #[label]
        span: Option<Span>,
    },

    #[error("Expected {expected} arguments for function call, but got {got}.")]
    FunctionArityMismatch {
        expected: usize,
        got: usize,
        #[label]
        span: Option<Span>,
    },

    #[error("The name `{name}` is not a function.")]
    NotAFunction {
        name: String,
        #[label]
        span: Option<Span>,
    },

    #[error("The name `{name}` is not a variable.")]
    NotAVariable {
        name: String,
        #[label]
        span: Option<Span>,
    },
}
