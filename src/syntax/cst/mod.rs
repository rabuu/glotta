use std::fmt;

use crate::syntax::token::{TokenId, TokenTable};
use crate::util::{Span, Table, define_table_id};

mod builder;
mod print;

pub use builder::build_cst;

define_table_id! { pub struct TreeId; }
pub type TreeTable = Table<TreeId, Tree>;

#[derive(Debug)]
pub struct Module<'src> {
    pub source: &'src str,
    pub tokens: TokenTable,
    pub trees: TreeTable,
    pub root: TreeId,
}

impl Module<'_> {
    pub fn span_of(&self, tree: TreeId) -> Option<Span> {
        let children = &self.trees.get(tree).children;

        let span_of_child = |child: &Child| match child {
            Child::Token(token) => Some(self.tokens.get(*token).span),
            Child::Tree(tree) => self.span_of(*tree),
        };

        let first = children.iter().find_map(span_of_child);
        let last = children.iter().rev().find_map(span_of_child);

        Some(first?.join(last?))
    }
}

#[derive(Debug)]
pub struct Tree {
    pub kind: TreeKind,
    pub children: Vec<Child>,
}

#[derive(Debug, Clone, Copy)]
pub enum TreeKind {
    Module,

    Function,

    Parameter,
    ParameterList,
    ArgumentList,

    TypeExpression,

    IntegerLiteral,
    FunctionCall,
    BuiltinCall,
    LocalBinding,
    Assignment,
    Conditional,
    Block,
    Loop,
    Break,
    Continue,

    Name,
    TypeName,

    Invalid,
}

impl fmt::Display for TreeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TreeKind::Module => write!(f, "module"),
            TreeKind::Function => write!(f, "function"),
            TreeKind::Parameter => write!(f, "parameter"),
            TreeKind::ParameterList => write!(f, "parameter list"),
            TreeKind::ArgumentList => write!(f, "argument list"),
            TreeKind::TypeExpression => write!(f, "type expression"),
            TreeKind::IntegerLiteral => write!(f, "integer literal"),
            TreeKind::FunctionCall => write!(f, "function call"),
            TreeKind::BuiltinCall => write!(f, "builtin call"),
            TreeKind::LocalBinding => write!(f, "local `let` binding"),
            TreeKind::Assignment => write!(f, "`set` assignment"),
            TreeKind::Conditional => write!(f, "conditional expression"),
            TreeKind::Block => write!(f, "block"),
            TreeKind::Loop => write!(f, "loop"),
            TreeKind::Break => write!(f, "break"),
            TreeKind::Continue => write!(f, "continue"),
            TreeKind::Name => write!(f, "name"),
            TreeKind::TypeName => write!(f, "type name"),
            TreeKind::Invalid => write!(f, "invalid tree"),
        }
    }
}

#[derive(Debug)]
pub enum Child {
    Token(TokenId),
    Tree(TreeId),
}
