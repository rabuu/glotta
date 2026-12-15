// See <https://matklad.github.io/2023/05/21/resilient-ll-parsing-tutorial.html>

use std::cell::Cell;

use crate::syntax::cst::{self, TreeKind};
use crate::syntax::token::{Token, TokenArena, TokenKind as Tok};

const FULL_FUEL: usize = 256;

type TokenIndex = usize;
type EventIndex = usize;

pub fn parse<'src>(source: &'src str, tokens: TokenArena) -> cst::Module<'src> {
    let events = Parser::new(source, &tokens).run();
    cst::build_cst(source, tokens, &events)
}

pub(in crate::syntax) enum ParsingEvent {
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
    events: Vec<ParsingEvent>,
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
            fuel: Cell::new(FULL_FUEL),
        }
    }

    pub fn run(mut self) -> Vec<ParsingEvent> {
        self.parse_module();
        self.events
    }

    fn parse_module(&mut self) {
        let mark = self.open();

        while !self.eof() {
            if self.at(Tok::Let) {
                self.parse_function();
                self.expect(Tok::Semicolon);
            } else {
                self.advance_as_invalid();
            }
        }

        self.close(mark, TreeKind::Module);
    }

    pub fn parse_function(&mut self) {
        assert!(self.at(Tok::Let));
        let mark = self.open();

        self.expect(Tok::Let);
        self.parse_name();
        self.expect(Tok::Colon);

        self.parse_or_skip(Tok::ParenL, Self::parse_parameter_list);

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

        self.expect(Tok::ParenL);

        while !self.at(Tok::ParenR) && !self.eof() {
            if self.at(Tok::Identifier) {
                self.parse_parameter();
            } else if self.at_any(PARAMETER_LIST_RECOVERY) {
                break;
            } else {
                self.advance_as_invalid();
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
            self.expect(Tok::Comma);
        }

        self.close(mark, TreeKind::Parameter);
    }

    fn parse_name(&mut self) {
        let mark = self.open();
        self.expect(Tok::Identifier);
        self.close(mark, TreeKind::Name);
    }

    fn parse_type_expression(&mut self) {
        let mark = self.open();
        self.parse_type_name();
        self.close(mark, TreeKind::TypeExpression);
    }

    fn parse_type_name(&mut self) {
        let mark = self.open();
        self.expect(Tok::Identifier);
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
            _ => self.advance_as_invalid(),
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

        self.parse_or_skip(Tok::ParenL, Self::parse_argument_list);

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

        self.expect(Tok::ParenL);

        while !self.at(Tok::ParenR) && !self.eof() {
            if self.at_expression_start() {
                self.parse_expression();
            } else if self.at_any(ARGUMENT_LIST_RECOVERY) {
                break;
            } else {
                self.advance_as_invalid();
                continue;
            }

            if !self.at(Tok::ParenR) {
                self.expect(Tok::Comma);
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
                self.advance_as_invalid();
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
        self.events.push(ParsingEvent::Open {
            kind: TreeKind::Invalid,
        });
        MarkOpened { event_index }
    }

    fn close(&mut self, mark: MarkOpened, kind: TreeKind) {
        self.events[mark.event_index] = ParsingEvent::Open { kind };
        self.events.push(ParsingEvent::Close);
    }

    fn advance(&mut self) {
        assert!(!self.eof());
        self.fuel.set(FULL_FUEL);
        self.events.push(ParsingEvent::Advance);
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

    fn expect(&mut self, kind: Tok) {
        self.eat(kind);
    }

    fn parse_or_skip(&mut self, starts_with: Tok, parse: impl FnOnce(&mut Self)) {
        if self.at(starts_with) {
            parse(self);
        } else {
            self.advance_as_invalid();
        }
    }

    fn advance_as_invalid(&mut self) {
        let m = self.open();
        if !self.eof() {
            self.advance();
        }
        self.close(m, TreeKind::Invalid);
    }
}
