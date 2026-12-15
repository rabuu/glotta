mod source_map;
pub use source_map::{FunctionSourceMap, SourceMap};

use crate::util::arena::{Arena, define_arena_id};

define_arena_id! { pub struct FunctionId; }
pub type FunctionArena = Arena<Function, FunctionId>;

define_arena_id! { pub struct BindingNameId; }
pub type BindingNameArena = Arena<BindingName, BindingNameId>;

define_arena_id! { pub struct BoundNameId; }
pub type BoundNameArena = Arena<BoundName, BoundNameId>;

define_arena_id! { pub struct ExpressionId; }
pub type ExpressionArena = Arena<Expression, ExpressionId>;

#[derive(Debug, Clone)]
pub struct Program {
    pub functions: FunctionArena,
}

#[derive(Debug, Clone)]
pub struct Function {
    /// The source name of the function.
    pub name: String,

    /// All bindings occurrences of names inside the function.
    pub binding_names: BindingNameArena,

    /// All bound occurrences of names inside the function.
    pub bound_names: BoundNameArena,

    /// All (sub-)expressions of the function body.
    pub expressions: ExpressionArena,

    /// The function parameters, as indices into the binding names table.
    pub parameters: Vec<BindingNameId>,

    /// The function's body expression, as index into the expression table.
    pub body: ExpressionId,
}

#[derive(Debug, Clone)]
pub struct BindingName {
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct BoundName {
    pub name: String,
}

#[derive(Debug, Clone)]
pub enum Expression {
    IntegerLiteral(i64),

    Name(BoundNameId),

    LocalBinding {
        name: BindingNameId,
        initializer: ExpressionId,
    },

    Assignment {
        lhs: ExpressionId,
        rhs: ExpressionId,
    },

    BuiltinCall {
        operator: BuiltinOperator,
        arguments: Vec<ExpressionId>,
    },

    FunctionCall {
        name: BoundNameId,
        arguments: Vec<ExpressionId>,
    },

    Conditional {
        condition: ExpressionId,
        then_branch: ExpressionId,
        else_branch: ExpressionId,
    },

    Block {
        statements: Vec<ExpressionId>,
        final_expression: ExpressionId,
    },

    Loop {
        body: ExpressionId,
    },

    Break,

    Continue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinOperator {
    // bitwise
    BitwiseNot,

    // logical
    Not,
    And,
    Or,

    // arithmetic
    Negation,
    Addition,
    Multiplication,
    Subtraction,
    Division,
    Remainder,

    // comparison
    Equal,
    NotEqual,
    LessThan,
    LessOrEqual,
    GreaterThan,
    GreaterOrEqual,
}
