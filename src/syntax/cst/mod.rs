use std::fmt;

use crate::syntax::token::{TokenArena, TokenId};
use crate::util::arena::{Arena, define_arena_id};
use crate::util::span::Span;

mod builder;
mod print;

pub(in crate::syntax) use builder::build_cst;

define_arena_id! { pub struct TreeId; }
pub type TreeArena = Arena<Tree, TreeId>;

#[derive(Debug)]
pub struct Module<'src> {
    pub source: &'src str,
    pub tokens: TokenArena,
    pub trees: TreeArena,
    pub root: TreeId,
}

impl<'src> Module<'src> {
    pub fn tree_span(&self, tree: TreeId) -> Option<Span> {
        let children = &self.trees.get(tree).children;

        let span_of_child = |child: &Child| match child {
            Child::Token(token) => Some(self.tokens.get(*token).span),
            Child::Tree(tree) => self.tree_span(*tree),
        };

        let first = children.iter().find_map(span_of_child);
        let last = children.iter().rev().find_map(span_of_child);

        Some(first?.join(last?))
    }

    pub fn text_of(&self, token: TokenId) -> &'src str {
        let span = self.tokens.get(token).span;
        let range: std::ops::Range<usize> = span.inner.into();
        &self.source[range]
    }
}

#[derive(Debug)]
pub struct Tree {
    pub kind: TreeKind,
    pub children: Vec<Child>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeKind {
    Module,

    Function,

    Parameter,
    ParameterList,
    ArgumentList,

    TypeExpression,

    IntegerLiteral,
    LocalBinding,
    Assignment,
    BuiltinCall,
    FunctionCall,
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
            TreeKind::LocalBinding => write!(f, "local `let` binding"),
            TreeKind::Assignment => write!(f, "`set` assignment"),
            TreeKind::BuiltinCall => write!(f, "builtin call"),
            TreeKind::FunctionCall => write!(f, "function call"),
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

impl Child {
    pub fn is_meaningful(&self, tokens: &TokenArena) -> bool {
        match self {
            Child::Token(token_id) => {
                let token = tokens.get(*token_id);
                !token.kind.is_trivia()
            }
            Child::Tree(_) => true,
        }
    }
}
