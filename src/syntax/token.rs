use std::fmt;

use crate::util::arena::{Arena, define_arena_id};
use crate::util::span::Span;

define_arena_id! { pub struct TokenId; }
pub type TokenArena = Arena<Token, TokenId>;

#[derive(Debug, Clone, Copy)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Identifier,

    // literals
    IntegerLiteral,

    // keywords
    Let,
    Set,
    If,
    Then,
    Else,
    Loop,
    Break,
    Continue,

    // braces
    ParenL,
    ParenR,
    CurlyL,
    CurlyR,

    // symbols
    Equals,
    Colon,
    Semicolon,
    Comma,
    Arrow,
    Hash,
    Minus,

    // trivia
    Comment,
    Whitespace,

    // special
    Eof,
    Invalid,
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenKind::Identifier => write!(f, "identifier"),
            TokenKind::IntegerLiteral => write!(f, "integer literal"),
            TokenKind::Let => write!(f, "`let`"),
            TokenKind::Set => write!(f, "`set`"),
            TokenKind::If => write!(f, "`if`"),
            TokenKind::Then => write!(f, "`then`"),
            TokenKind::Else => write!(f, "`else`"),
            TokenKind::Loop => write!(f, "`loop`"),
            TokenKind::Break => write!(f, "`break`"),
            TokenKind::Continue => write!(f, "`continue`"),
            TokenKind::ParenL => write!(f, "`(`"),
            TokenKind::ParenR => write!(f, "`)`"),
            TokenKind::CurlyL => write!(f, "`{{`"),
            TokenKind::CurlyR => write!(f, "`}}`"),
            TokenKind::Equals => write!(f, "`=`"),
            TokenKind::Colon => write!(f, "`:`"),
            TokenKind::Semicolon => write!(f, "`;`"),
            TokenKind::Comma => write!(f, "`,`"),
            TokenKind::Arrow => write!(f, "`->`"),
            TokenKind::Hash => write!(f, "`#`"),
            TokenKind::Minus => write!(f, "`-`"),
            TokenKind::Comment => write!(f, "comment"),
            TokenKind::Whitespace => write!(f, "whitespace"),
            TokenKind::Eof => write!(f, "end of file"),
            TokenKind::Invalid => write!(f, "invalid token"),
        }
    }
}

impl Token {
    pub fn eof(source: &str) -> Self {
        let end = source.len();
        Self {
            kind: TokenKind::Eof,
            span: Span::from(end..end),
        }
    }
}

impl TokenKind {
    pub fn is_trivia(&self) -> bool {
        matches!(self, TokenKind::Comment | TokenKind::Whitespace)
    }
}
