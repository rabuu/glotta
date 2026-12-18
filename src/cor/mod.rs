mod print;
pub mod sema;
mod source_map;

pub use print::PrettyPrinter;
pub use source_map::{FunctionSourceMap, SourceMap};

use crate::syntax::cst;
use crate::util::arena::{Arena, define_arena_id};
use crate::util::span::Span;

define_arena_id! { pub struct FunctionId; }
pub type FunctionArena = Arena<Function, FunctionId>;

define_arena_id! { pub struct BindingNameId; }
pub type BindingNameArena = Arena<BindingName, BindingNameId>;

define_arena_id! { pub struct BoundNameId; }
pub type BoundNameArena = Arena<BoundName, BoundNameId>;

define_arena_id! { pub struct ExpressionId; }
pub type ExpressionArena = Arena<Expression, ExpressionId>;

#[derive(Debug)]
pub struct Program<'src> {
    pub cst: cst::Module<'src>,
    pub source_map: SourceMap,
    pub functions: FunctionArena,
}

impl<'src> Program<'src> {
    pub fn function_span(&self, function: FunctionId) -> Option<Span> {
        let function_source_map = self.source_map.functions.get(function);
        let tree = function_source_map.function;
        self.cst.span_of(tree)
    }

    pub fn binding_name_span(&self, function: FunctionId, name: BindingNameId) -> Option<Span> {
        let function_source_map = self.source_map.functions.get(function);
        let tree = function_source_map.binding_names.get(name);
        self.cst.span_of(*tree)
    }

    pub fn bound_name_span(&self, function: FunctionId, name: BoundNameId) -> Option<Span> {
        let function_source_map = self.source_map.functions.get(function);
        let tree = function_source_map.bound_names.get(name);
        self.cst.span_of(*tree)
    }

    pub fn expression_span(&self, function: FunctionId, expression: ExpressionId) -> Option<Span> {
        let function_source_map = self.source_map.functions.get(function);
        let tree = function_source_map.expressions.get(expression);
        self.cst.span_of(*tree)
    }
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
