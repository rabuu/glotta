// See <https://matklad.github.io/2023/05/21/resilient-ll-parsing-tutorial.html>

use std::cell::Cell;

use miette::Diagnostic;
use thiserror::Error;

use crate::syntax::cst::{self, TreeKind};
use crate::syntax::token::{Token, TokenArena, TokenKind};
use crate::util::span::Span;

const FULL_FUEL: usize = 256;

type Tok = TokenKind;
type TokenIndex = usize;
type EventIndex = usize;

pub fn parse<'src>(
    source: &'src str,
    tokens: TokenArena,
) -> (cst::Module<'src>, Vec<ParsingError>) {
    let mut parser = Parser::new(source, &tokens);
    parser.parse_module();
    let (events, errors) = parser.finish();
    let module = cst::build_cst(source, tokens, &events);
    (module, errors)
}

#[derive(Debug, Error, Diagnostic)]
#[error("Expected {expected} but found {found}.")]
pub struct ParsingError {
    expected: ExpectedInput,
    found: TokenKind,
    #[label]
    span: Span,
}

#[derive(Debug)]
pub enum ExpectedInput {
    Token(TokenKind),
    Tree(TreeKind),
    Item,
    Expression,
    CommaOrEnd,
}

impl std::fmt::Display for ExpectedInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExpectedInput::Token(TokenKind::Invalid) => write!(f, "invalid character"),
            ExpectedInput::Token(token) => write!(f, "{token}"),
            ExpectedInput::Tree(tree) => write!(f, "{tree}"),
            ExpectedInput::Item => write!(f, "a top-level item"),
            ExpectedInput::Expression => write!(f, "an expression"),
            ExpectedInput::CommaOrEnd => write!(f, "comma or end of list"),
        }
    }
}

pub enum Event {
    Open { kind: TreeKind },
    Close,
    Advance,
}

struct MarkOpened {
    event_index: EventIndex,
}

struct Parser<'src> {
    source: &'src str,
    tokens: Vec<Token>,
    next_token: TokenIndex,
    events: Vec<Event>,
    errors: Vec<ParsingError>,
    fuel: Cell<usize>,
}

impl<'src> Parser<'src> {
    pub fn new(source: &'src str, tokens: &TokenArena) -> Self {
        let tokens = tokens
            .inner()
            .iter()
            .filter(|token| !token.kind.is_trivia())
            .copied()
            .collect();

        Self {
            source,
            tokens,
            next_token: 0,
            events: Vec::new(),
            errors: Vec::new(),
            fuel: Cell::new(FULL_FUEL),
        }
    }

    pub fn finish(self) -> (Vec<Event>, Vec<ParsingError>) {
        (self.events, self.errors)
    }

    pub fn parse_module(&mut self) {
        let mark = self.open();

        while !self.eof() {
            if self.at(Tok::Let) {
                self.parse_function();
                self.expect(Tok::Semicolon);
            } else {
                let found = self.current_token();
                self.advance_with_error(ParsingError {
                    expected: ExpectedInput::Item,
                    found: found.kind,
                    span: found.span,
                });
            }
        }

        self.close(mark, TreeKind::Module);
    }

    pub fn parse_function(&mut self) {
        assert!(self.at(Tok::Let));
        let mark = self.open();

        self.expect(Tok::Let);
        self.expect(Tok::Identifier);
        self.expect(Tok::Colon);

        self.parse_or_skip(
            Tok::ParenL,
            TreeKind::ParameterList,
            Self::parse_parameter_list,
        );

        self.expect(Tok::Arrow);
        self.parse_type_expression();
        self.expect(Tok::Equals);
        self.parse_expression();

        self.close(mark, TreeKind::Function);
    }

    fn parse_parameter_list(&mut self) {
        const PARAMETER_LIST_RECOVERY: &[Tok] =
            &[Tok::Arrow, Tok::Equals, Tok::Semicolon, Tok::Let];

        assert!(self.at(Tok::ParenL));
        let mark = self.open();

        self.expect_because(Tok::ParenL, ExpectedInput::Tree(TreeKind::ParameterList));

        while !self.at(Tok::ParenR) && !self.eof() {
            if self.at(Tok::Identifier) {
                self.parse_parameter();
            } else if self.at_any(PARAMETER_LIST_RECOVERY) {
                break;
            } else {
                let found = self.current_token();
                self.advance_with_error(ParsingError {
                    expected: ExpectedInput::Tree(TreeKind::Parameter),
                    found: found.kind,
                    span: found.span,
                });
            }
        }

        self.expect(Tok::ParenR);

        self.close(mark, TreeKind::ParameterList);
    }

    fn parse_parameter(&mut self) {
        assert!(self.at(Tok::Identifier));
        let mark = self.open();

        self.parse_name();
        self.expect(Tok::Colon);
        self.parse_type_expression();

        if !self.at(Tok::ParenR) {
            self.expect_because(Tok::Comma, ExpectedInput::CommaOrEnd);
        }

        self.close(mark, TreeKind::Parameter);
    }

    fn parse_name(&mut self) {
        let mark = self.open();
        self.expect_because(Tok::Identifier, ExpectedInput::Tree(TreeKind::Name));
        self.close(mark, TreeKind::Name);
    }

    fn parse_type_expression(&mut self) {
        let mark = self.open();
        self.parse_type_name();
        self.close(mark, TreeKind::TypeExpression);
    }

    fn parse_type_name(&mut self) {
        let mark = self.open();
        self.expect_because(Tok::Identifier, ExpectedInput::Tree(TreeKind::TypeName));
        self.close(mark, TreeKind::TypeName);
    }

    fn parse_expression(&mut self) {
        match self.current_token().kind {
            Tok::IntegerLiteral => self.parse_integer_literal(),
            Tok::Hash => self.parse_builtin_call(),
            Tok::Identifier => {
                if self.peek(1).kind == Tok::ParenL {
                    self.parse_function_call();
                } else {
                    self.parse_name();
                }
            }
            Tok::Let => self.parse_local_binding(),
            Tok::Set => self.parse_assignment(),
            Tok::If => self.parse_conditional(),
            Tok::CurlyL => self.parse_block(),
            Tok::Loop => self.parse_loop(),
            Tok::Break => self.parse_break(),
            Tok::Continue => self.parse_continue(),
            _ => {
                let found = self.current_token();
                self.advance_with_error(ParsingError {
                    expected: ExpectedInput::Expression,
                    found: found.kind,
                    span: found.span,
                });
            }
        }
    }

    fn parse_integer_literal(&mut self) {
        assert!(self.at(Tok::IntegerLiteral));
        let mark = self.open();
        self.expect(Tok::IntegerLiteral);
        self.close(mark, TreeKind::IntegerLiteral);
    }

    fn parse_builtin_call(&mut self) {
        assert!(self.at(Tok::Hash));
        let mark = self.open();

        self.expect(Tok::Hash);
        self.expect(Tok::Identifier);

        self.parse_or_skip(
            Tok::ParenL,
            TreeKind::ArgumentList,
            Self::parse_argument_list,
        );

        self.close(mark, TreeKind::BuiltinCall);
    }

    fn parse_function_call(&mut self) {
        assert!(self.at(Tok::Identifier) && self.peek(1).kind == Tok::ParenL);
        let mark = self.open();

        self.parse_name();
        self.parse_argument_list();

        self.close(mark, TreeKind::FunctionCall);
    }

    fn parse_argument_list(&mut self) {
        const ARGUMENT_LIST_RECOVERY: &[Tok] = &[Tok::Semicolon, Tok::CurlyR, Tok::Then, Tok::Else];

        assert!(self.at(Tok::ParenL));
        let mark = self.open();

        self.expect_because(Tok::ParenL, ExpectedInput::Tree(TreeKind::ArgumentList));

        while !self.at(Tok::ParenR) && !self.eof() {
            if self.at_expression_start() {
                self.parse_expression();
            } else if self.at_any(ARGUMENT_LIST_RECOVERY) {
                break;
            } else {
                let found = self.current_token();
                self.advance_with_error(ParsingError {
                    expected: ExpectedInput::Expression,
                    found: found.kind,
                    span: found.span,
                });
                continue;
            }

            if !self.at(Tok::ParenR) {
                self.expect_because(Tok::Comma, ExpectedInput::CommaOrEnd);
            }
        }

        self.expect(Tok::ParenR);

        self.close(mark, TreeKind::ArgumentList);
    }

    fn parse_local_binding(&mut self) {
        assert!(self.at(Tok::Let));
        let mark = self.open();

        self.expect(Tok::Let);
        self.parse_name();
        self.expect(Tok::Equals);
        self.parse_expression();

        self.close(mark, TreeKind::LocalBinding);
    }

    fn parse_assignment(&mut self) {
        assert!(self.at(Tok::Set));
        let mark = self.open();

        self.expect(Tok::Set);
        self.parse_expression();
        self.expect(Tok::Equals);
        self.parse_expression();

        self.close(mark, TreeKind::Assignment);
    }

    fn parse_conditional(&mut self) {
        assert!(self.at(Tok::If));
        let mark = self.open();

        self.expect(Tok::If);
        self.parse_expression();
        self.expect(Tok::Then);
        self.parse_expression();
        self.expect(Tok::Else);
        self.parse_expression();

        self.close(mark, TreeKind::Conditional);
    }

    fn parse_block(&mut self) {
        assert!(self.at(Tok::CurlyL));
        let mark = self.open();

        self.expect(Tok::CurlyL);

        loop {
            if self.at_expression_start() {
                self.parse_expression();
            } else if self.at(Tok::CurlyR) || self.eof() {
                break;
            } else {
                let found = self.current_token();
                self.advance_with_error(ParsingError {
                    expected: ExpectedInput::Expression,
                    found: found.kind,
                    span: found.span,
                });
                continue;
            }

            if !self.eat(Tok::Semicolon) || self.at(Tok::CurlyR) {
                break;
            }
        }

        self.expect(Tok::CurlyR);

        self.close(mark, TreeKind::Block);
    }

    fn parse_loop(&mut self) {
        assert!(self.at(Tok::Loop));
        let mark = self.open();

        self.expect(Tok::Loop);
        self.parse_expression();

        self.close(mark, TreeKind::Loop);
    }

    fn parse_break(&mut self) {
        assert!(self.at(Tok::Break));
        let mark = self.open();
        self.expect(Tok::Break);
        self.close(mark, TreeKind::Break);
    }

    fn parse_continue(&mut self) {
        assert!(self.at(Tok::Continue));
        let mark = self.open();
        self.expect(Tok::Continue);
        self.close(mark, TreeKind::Continue);
    }

    fn open(&mut self) -> MarkOpened {
        let event_index = self.events.len();
        self.events.push(Event::Open {
            kind: TreeKind::Invalid,
        });
        MarkOpened { event_index }
    }

    fn close(&mut self, mark: MarkOpened, kind: TreeKind) {
        self.events[mark.event_index] = Event::Open { kind };
        self.events.push(Event::Close);
    }

    fn advance(&mut self) {
        assert!(!self.eof());
        self.fuel.set(FULL_FUEL);
        self.events.push(Event::Advance);
        self.next_token += 1;
    }

    fn eof(&self) -> bool {
        self.next_token == self.tokens.len()
    }

    fn peek(&self, lookahead: usize) -> Token {
        if self.fuel.get() == 0 {
            panic!("parser is stuck");
        } else {
            self.fuel.set(self.fuel.get() - 1);
        }

        self.tokens
            .get(self.next_token + lookahead)
            .copied()
            .unwrap_or_else(|| Token::eof(self.source))
    }

    fn current_token(&self) -> Token {
        self.peek(0)
    }

    fn at(&self, kind: Tok) -> bool {
        self.current_token().kind == kind
    }

    fn at_any(&self, kinds: &[Tok]) -> bool {
        kinds.contains(&self.current_token().kind)
    }

    fn at_expression_start(&self) -> bool {
        const EXPRESSION_FIRST: &[Tok] = &[
            Tok::IntegerLiteral,
            Tok::Hash,
            Tok::Identifier,
            Tok::Let,
            Tok::Set,
            Tok::If,
            Tok::CurlyL,
            Tok::Loop,
            Tok::Break,
            Tok::Continue,
        ];

        self.at_any(EXPRESSION_FIRST)
    }

    fn eat(&mut self, kind: Tok) -> bool {
        if self.at(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_because(&mut self, kind: Tok, reason: ExpectedInput) {
        if self.eat(kind) {
            return;
        }

        let found = self.current_token();
        self.errors.push(ParsingError {
            expected: reason,
            found: found.kind,
            span: found.span,
        })
    }

    fn expect(&mut self, kind: Tok) {
        self.expect_because(kind, ExpectedInput::Token(kind));
    }

    fn parse_or_skip(&mut self, starts_with: Tok, tree: TreeKind, parse: impl FnOnce(&mut Self)) {
        if self.at(starts_with) {
            parse(self);
        } else {
            let found = self.current_token();
            self.advance_with_error(ParsingError {
                expected: ExpectedInput::Tree(tree),
                found: found.kind,
                span: found.span,
            });
        }
    }

    fn advance_with_error(&mut self, error: ParsingError) {
        let m = self.open();
        self.errors.push(error);
        if !self.eof() {
            self.advance();
        }
        self.close(m, TreeKind::Invalid);
    }
}
