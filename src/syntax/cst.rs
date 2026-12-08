use crate::syntax::token::{TokenId, TokenTable};
use crate::table::{Table, define_table_id};

define_table_id! {
    pub struct TreeId;
}

pub type TreeTable = Table<TreeId, Tree>;

pub struct Module<'src> {
    pub source: &'src str,
    pub tokens: TokenTable,
    pub trees: TreeTable,
    pub root: TreeId,
}

pub struct Tree {
    pub kind: TreeKind,
    pub children: Vec<Child>,
}

pub enum TreeKind {
    Module,

    Function,

    Parameter,
    ParameterList,
    ArgumentList,

    TypeExpression,

    Expression,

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

pub enum Child {
    Token(TokenId),
    Tree(TreeId),
}
