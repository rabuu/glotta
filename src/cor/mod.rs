use crate::util::{Table, define_table_id};

define_table_id! { pub struct FunctionId; }
pub type FunctionTable = Table<FunctionId, Function>;

define_table_id! { pub struct BindingNameId; }
pub type BindingNameTable = Table<BindingNameId, BindingName>;

define_table_id! { pub struct BoundNameId; }
pub type BoundNameTable = Table<BoundNameId, BoundName>;

define_table_id! { pub struct ExpressionId; }
pub type ExpressionTable = Table<ExpressionId, Expression>;

#[derive(Debug, Clone)]
pub struct Program {
    pub functions: FunctionTable,
}

#[derive(Debug, Clone)]
pub struct Function {
    /// The source name of the function.
    pub name: String,

    /// All bindings occurrences of names inside the function.
    pub binding_names: BindingNameTable,

    /// All bound occurrences of names inside the function.
    pub bound_names: BoundNameTable,

    /// All (sub-)expressions of the function body.
    pub expressions: ExpressionTable,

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

    Call {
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
