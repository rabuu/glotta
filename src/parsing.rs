use miette::Diagnostic;
use thiserror::Error;

use crate::arena::Arena;
use crate::ast;
use crate::lexing::Lexer;
use crate::span::{Span, Spanned};
use crate::token::{Token, TokenKind, TokenStream};

type Result<T> = std::result::Result<T, ParsingError>;

#[derive(Debug, Error, Diagnostic)]
pub enum ParsingError {
    #[error("Invalid token")]
    InvalidToken {
        #[label]
        span: Span,
    },

    #[error("Expected {expected} but got {got}.")]
    UnexpectedToken {
        expected: String,
        got: TokenKind,
        #[label]
        span: Span,
    },

    #[error("Expected {expected} but got EOF.")]
    UnexpectedEof { expected: String },

    #[error("Expected EOF but got {token}.")]
    ExtraToken {
        token: TokenKind,
        #[label]
        span: Span,
    },

    #[error("Failed to parse integer literal.")]
    InvalidIntegerLiteral {
        #[source]
        error: std::num::ParseIntError,
        #[label]
        span: Span,
    },

    #[error("Encountered unknown builtin `{got}`.")]
    UnknownBuiltin {
        got: String,
        #[label]
        span: Span,
    },
}

pub fn parse<'src>(lexer: Lexer<'src>) -> Result<ast::Program> {
    Parser {
        source: lexer.source(),
        tokens: TokenStream::new(lexer, vec![TokenKind::Whitespace, TokenKind::Comment]),
    }
    .parse_program()
}

struct Parser<'src> {
    source: &'src str,
    tokens: TokenStream<'src>,
}

impl<'src> Parser<'src> {
    fn parse_program(mut self) -> Result<ast::Program> {
        let mut functions = Arena::new();

        while self.tokens.peek().is_some() {
            let function = self.parse_function_definition()?;
            functions.alloc(function);
        }

        self.expect_eof()?;

        let span = if let Some(first) = functions.first() {
            let last = functions
                .last()
                .expect("there must be at least one function");
            first.to(last)
        } else {
            Span::from(0..0)
        };

        Ok(ast::Program { functions, span })
    }

    fn parse_function_definition(&mut self) -> Result<ast::FunctionDefinition> {
        let let_kw = self.expect(TokenKind::Let)?;
        let name = self.parse_name()?;
        self.expect(TokenKind::Colon)?;
        let parameters = self.parse_parameters()?;
        self.expect(TokenKind::Arrow)?;
        self.expect(TokenKind::Int)?;
        self.expect(TokenKind::Equals)?;
        let body = self.parse_expression()?;

        let span = let_kw.to(&body);

        Ok(ast::FunctionDefinition {
            name,
            parameters,
            body,
            span,
        })
    }

    fn parse_parameters(&mut self) -> Result<ast::ParameterList> {
        let left = self.expect(TokenKind::ParenL)?;

        let mut parameters = Vec::new();

        loop {
            let Some(next_token) = self.tokens.peek() else {
                return Err(ParsingError::UnexpectedEof {
                    expected: "parameter list".to_string(),
                });
            };

            if next_token.kind == TokenKind::ParenR {
                break;
            }

            let parameter = self.parse_parameter()?;
            parameters.push(parameter);

            let Some(next_token) = self.tokens.peek() else {
                return Err(ParsingError::UnexpectedEof {
                    expected: format!("{} or {}", TokenKind::ParenR, TokenKind::Comma),
                });
            };

            match next_token.kind {
                TokenKind::ParenR => break,
                TokenKind::Comma => {
                    self.expect(TokenKind::Comma).unwrap();
                    continue;
                }
                _ => {
                    return Err(ParsingError::UnexpectedToken {
                        expected: format!("{} or {}", TokenKind::ParenR, TokenKind::Comma),
                        got: next_token.kind,
                        span: next_token.span,
                    });
                }
            }
        }

        let right = self.expect(TokenKind::ParenR)?;

        Ok(ast::ParameterList {
            parameters: parameters,
            span: left.to(right),
        })
    }

    fn parse_parameter(&mut self) -> Result<ast::Parameter> {
        let variable = self.parse_variable()?;
        self.expect(TokenKind::Colon)?;
        let typ = self.expect(TokenKind::Int)?;

        let span = variable.to(typ);

        Ok(ast::Parameter { variable, span })
    }

    fn parse_expression(&mut self) -> Result<ast::Expression> {
        let Some(first_token) = self.tokens.peek() else {
            return Err(ParsingError::UnexpectedEof {
                expected: String::from("an expression"),
            });
        };

        match first_token.kind {
            TokenKind::IntegerLiteral => {
                let constant = self.parse_integer_constant()?;
                Ok(ast::Expression::Constant(constant))
            }
            TokenKind::Hash => {
                let builtin_call = self.parse_builtin_call()?;
                Ok(ast::Expression::BuiltinCall(builtin_call))
            }
            TokenKind::Identifier => {
                let next_token = self.tokens.peek_kind_n(1);
                if next_token == Some(TokenKind::ParenL) {
                    let function_call = self.parse_function_call()?;
                    Ok(ast::Expression::FunctionCall(function_call))
                } else {
                    let variable = self.parse_variable()?;
                    Ok(ast::Expression::Variable(variable))
                }
            }
            TokenKind::Let => {
                let declaration = self.parse_declaration()?;
                Ok(ast::Expression::Declaration(declaration))
            }
            TokenKind::Set => {
                let assignment = self.parse_assignment()?;
                Ok(ast::Expression::Assignment(assignment))
            }
            TokenKind::If => {
                let conditional = self.parse_conditional()?;
                Ok(ast::Expression::Conditional(conditional))
            }
            TokenKind::CurlyL => {
                let block = self.parse_block()?;
                Ok(ast::Expression::Block(block))
            }
            TokenKind::Loop => {
                let loop_expr = self.parse_loop()?;
                Ok(ast::Expression::Loop(loop_expr))
            }
            TokenKind::Break => {
                let break_expr = self.parse_break()?;
                Ok(ast::Expression::Break(break_expr))
            }
            TokenKind::Continue => {
                let continue_expr = self.parse_continue()?;
                Ok(ast::Expression::Continue(continue_expr))
            }
            got => Err(ParsingError::UnexpectedToken {
                expected: String::from("an expression"),
                got,
                span: first_token.span,
            }),
        }
    }

    fn parse_name(&mut self) -> Result<ast::Name> {
        let token = self.expect(TokenKind::Identifier)?;
        let identifier = self.slice(token.span).to_owned();

        Ok(ast::Name {
            id: 0,
            identifier,
            span: token.span,
        })
    }

    fn parse_integer_constant(&mut self) -> Result<ast::IntegerConstant> {
        let token = self.expect(TokenKind::IntegerLiteral)?;
        let source = self.slice(token.span).replace('_', "");

        let value: i32 = source
            .parse()
            .map_err(|error| ParsingError::InvalidIntegerLiteral {
                error,
                span: token.span,
            })?;

        Ok(ast::IntegerConstant {
            value,
            span: token.span,
        })
    }

    fn parse_variable(&mut self) -> Result<ast::Variable> {
        let name = self.parse_name()?;
        Ok(ast::Variable { name })
    }

    fn parse_declaration(&mut self) -> Result<ast::Declaration> {
        let let_kw = self.expect(TokenKind::Let)?;
        let variable = self.parse_variable()?;
        self.expect(TokenKind::Equals)?;
        let initializer = self.parse_expression()?;
        let span = let_kw.to(&initializer);

        Ok(ast::Declaration {
            variable,
            initializer: Box::new(initializer),
            span,
        })
    }

    fn parse_assignment(&mut self) -> Result<ast::Assignment> {
        let set_kw = self.expect(TokenKind::Set)?;
        let lhs = self.parse_expression()?;
        self.expect(TokenKind::Equals)?;
        let rhs = self.parse_expression()?;
        let span = set_kw.to(&rhs);

        Ok(ast::Assignment {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            span,
        })
    }

    fn parse_builtin_call(&mut self) -> Result<ast::BuiltinCall> {
        let start = self.expect(TokenKind::Hash)?;

        let builtin = self.parse_name()?;
        let kind = match builtin.identifier.as_str() {
            "bit_not" => ast::BuiltinOperatorKind::BitwiseNot,
            "neg" => ast::BuiltinOperatorKind::Negation,
            "not" => ast::BuiltinOperatorKind::Not,
            "add" => ast::BuiltinOperatorKind::Addition,
            "mul" => ast::BuiltinOperatorKind::Multiplication,
            "sub" => ast::BuiltinOperatorKind::Subtraction,
            "div" => ast::BuiltinOperatorKind::Division,
            "rem" => ast::BuiltinOperatorKind::Remainder,
            "and" => ast::BuiltinOperatorKind::And,
            "or" => ast::BuiltinOperatorKind::Or,
            "eq" => ast::BuiltinOperatorKind::Equal,
            "neq" => ast::BuiltinOperatorKind::NotEqual,
            "lt" => ast::BuiltinOperatorKind::LessThan,
            "leq" => ast::BuiltinOperatorKind::LessOrEqual,
            "gt" => ast::BuiltinOperatorKind::GreaterThan,
            "geq" => ast::BuiltinOperatorKind::GreaterOrEqual,
            got => {
                return Err(ParsingError::UnknownBuiltin {
                    got: got.to_string(),
                    span: start.to(builtin),
                });
            }
        };

        let arguments = self.parse_arguments()?;
        let end = arguments.span;

        Ok(ast::BuiltinCall {
            operator: ast::BuiltinOperator {
                kind,
                span: start.to(builtin),
            },
            arguments,
            span: start.to(end),
        })
    }

    fn parse_function_call(&mut self) -> Result<ast::FunctionCall> {
        let function_name = self.parse_name()?;
        let arguments = self.parse_arguments()?;
        let span = function_name.to(&arguments);

        Ok(ast::FunctionCall {
            function_name,
            arguments,
            span,
        })
    }

    fn parse_arguments(&mut self) -> Result<ast::ArgumentList> {
        let left = self.expect(TokenKind::ParenL)?;

        let mut arguments = Vec::new();

        loop {
            let Some(next_token) = self.tokens.peek() else {
                return Err(ParsingError::UnexpectedEof {
                    expected: "argument list".to_string(),
                });
            };

            if next_token.kind == TokenKind::ParenR {
                break;
            }

            let argument = self.parse_expression()?;
            arguments.push(argument);

            let Some(next_token) = self.tokens.peek() else {
                return Err(ParsingError::UnexpectedEof {
                    expected: format!("{} or {}", TokenKind::ParenR, TokenKind::Comma),
                });
            };

            match next_token.kind {
                TokenKind::ParenR => break,
                TokenKind::Comma => {
                    self.expect(TokenKind::Comma).unwrap();
                    continue;
                }
                _ => {
                    return Err(ParsingError::UnexpectedToken {
                        expected: format!("{} or {}", TokenKind::ParenR, TokenKind::Comma),
                        got: next_token.kind,
                        span: next_token.span,
                    });
                }
            }
        }

        let right = self.expect(TokenKind::ParenR)?;

        Ok(ast::ArgumentList {
            arguments,
            span: left.to(right),
        })
    }

    fn parse_conditional(&mut self) -> Result<ast::Conditional> {
        let if_kw = self.expect(TokenKind::If)?;
        let condition = self.parse_expression()?;
        let _then_kw = self.expect(TokenKind::Then)?;
        let then_branch = self.parse_expression()?;
        let _else_kw = self.expect(TokenKind::Else)?;
        let else_branch = self.parse_expression()?;

        let span = if_kw.to(&else_branch);

        Ok(ast::Conditional {
            condition: Box::new(condition),
            then_branch: Box::new(then_branch),
            else_branch: Box::new(else_branch),
            span,
        })
    }

    fn parse_block(&mut self) -> Result<ast::Block> {
        let start = self.expect(TokenKind::CurlyL)?;

        let mut statements = Vec::new();

        let final_expression = loop {
            let expression = self.parse_expression()?;

            if self.tokens.peek_kind() == Some(TokenKind::Semicolon) {
                self.expect(TokenKind::Semicolon)?;
                statements.push(expression);
            } else {
                break expression;
            }
        };

        let end = self.expect(TokenKind::CurlyR)?;

        Ok(ast::Block {
            statements,
            final_expression: Box::new(final_expression),
            span: start.to(end),
        })
    }

    fn parse_loop(&mut self) -> Result<ast::Loop> {
        let loop_kw = self.expect(TokenKind::Loop)?;
        let body = self.parse_expression()?;
        let span = loop_kw.to(&body);

        Ok(ast::Loop {
            id: 0,
            body: Box::new(body),
            span,
        })
    }

    fn parse_break(&mut self) -> Result<ast::Break> {
        let break_kw = self.expect(TokenKind::Break)?;
        let span = break_kw.span();
        Ok(ast::Break { id: 0, span })
    }

    fn parse_continue(&mut self) -> Result<ast::Continue> {
        let continue_kw = self.expect(TokenKind::Continue)?;
        let span = continue_kw.span();
        Ok(ast::Continue { id: 0, span })
    }

    fn slice(&self, span: Span) -> &'src str {
        &self.source[span.inner]
    }

    fn expect(&mut self, kind: TokenKind) -> Result<Token> {
        match self.tokens.next() {
            Some(token) if token.kind == kind => Ok(token),
            Some(token) => Err(ParsingError::UnexpectedToken {
                expected: kind.to_string(),
                got: token.kind,
                span: token.span,
            }),
            None => Err(ParsingError::UnexpectedEof {
                expected: kind.to_string(),
            }),
        }
    }

    fn expect_eof(&mut self) -> Result<()> {
        match self.tokens.next() {
            None => Ok(()),
            Some(token) => Err(ParsingError::ExtraToken {
                token: token.kind,
                span: token.span,
            }),
        }
    }
}
