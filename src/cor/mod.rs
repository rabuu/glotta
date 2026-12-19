mod print;
pub mod sema;
mod source_map;

pub use print::PrettyPrinter;
pub use source_map::{BodySourceMap, FunctionSourceMap, SourceMap};

use crate::util::arena::{Arena, define_arena_id};

define_arena_id! { pub struct FunctionId; }
pub type FunctionArena = Arena<Function, FunctionId>;

define_arena_id! { pub struct BodyId; }
pub type BodyArena = Arena<Body, BodyId>;

define_arena_id! { pub struct BindingNameId; }
pub type BindingNameArena = Arena<BindingName, BindingNameId>;

define_arena_id! { pub struct BoundNameId; }
pub type BoundNameArena = Arena<BoundName, BoundNameId>;

define_arena_id! { pub struct ExpressionId; }
pub type ExpressionArena = Arena<Expression, ExpressionId>;

#[derive(Debug)]
pub struct Program {
    pub source_map: SourceMap,
    pub bodies: BodyArena,
    pub functions: FunctionArena,
}

#[derive(Debug, Clone)]
pub struct Function {
    /// The source name of the function.
    pub name: String,

    /// The function parameters, as indices into the body's binding names arena.
    pub parameters: Vec<BindingNameId>,

    /// The function body, as index into the program's body arena.
    pub body: BodyId,
}

#[derive(Debug, Clone)]
pub struct Body {
    /// All bindings occurrences of names inside the body.
    pub binding_names: BindingNameArena,

    /// All bound occurrences of names inside the body.
    pub bound_names: BoundNameArena,

    /// All (sub-)expressions of the body.
    pub expressions: ExpressionArena,

    /// The body's root expression, as index into the expression arena.
    pub root: ExpressionId,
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

impl Expression {
    pub fn subexpressions(&self) -> impl Iterator<Item = ExpressionId> {
        let mut children = Vec::new();
        match self {
            Expression::IntegerLiteral(_) => (),
            Expression::Name(_) => (),
            Expression::LocalBinding {
                name: _,
                initializer,
            } => children.push(*initializer),
            Expression::Assignment { lhs, rhs } => {
                children.push(*lhs);
                children.push(*rhs);
            }
            Expression::BuiltinCall {
                operator: _,
                arguments,
            } => {
                children.extend(arguments);
            }
            Expression::FunctionCall { name: _, arguments } => {
                children.extend(arguments);
            }
            Expression::Conditional {
                condition,
                then_branch,
                else_branch,
            } => {
                children.push(*condition);
                children.push(*then_branch);
                children.push(*else_branch);
            }
            Expression::Block {
                statements,
                final_expression,
            } => {
                children.extend(statements);
                children.push(*final_expression);
            }
            Expression::Loop { body } => children.push(*body),
            Expression::Break => (),
            Expression::Continue => (),
        }
        children.into_iter()
    }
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

impl std::fmt::Display for BuiltinOperator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BitwiseNot => write!(f, "bnot"),
            Self::Not => write!(f, "not"),
            Self::And => write!(f, "and"),
            Self::Or => write!(f, "or"),
            Self::Negation => write!(f, "neg"),
            Self::Addition => write!(f, "add"),
            Self::Multiplication => write!(f, "mul"),
            Self::Subtraction => write!(f, "sub"),
            Self::Division => write!(f, "div"),
            Self::Remainder => write!(f, "rem"),
            Self::Equal => write!(f, "eq"),
            Self::NotEqual => write!(f, "neq"),
            Self::LessThan => write!(f, "lt"),
            Self::LessOrEqual => write!(f, "lte"),
            Self::GreaterThan => write!(f, "gt"),
            Self::GreaterOrEqual => write!(f, "gte"),
        }
    }
}

impl std::str::FromStr for BuiltinOperator {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "bnot" => Self::BitwiseNot,
            "not" => Self::Not,
            "and" => Self::And,
            "or" => Self::Or,
            "neg" => Self::Negation,
            "add" => Self::Addition,
            "mul" => Self::Multiplication,
            "sub" => Self::Subtraction,
            "div" => Self::Division,
            "rem" => Self::Remainder,
            "eq" => Self::Equal,
            "neq" => Self::NotEqual,
            "lt" => Self::LessThan,
            "lte" => Self::LessOrEqual,
            "gt" => Self::GreaterThan,
            "gte" => Self::GreaterOrEqual,
            _ => return Err(()),
        })
    }
}
