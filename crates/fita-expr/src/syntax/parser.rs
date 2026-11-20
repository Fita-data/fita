//! Recursive descent parser that turns tokens into a [`Syntax`] tree.

use super::lexer::{tokenize, Token, TokenKind};
use super::tree::{Argument, Call, Comparison, Syntax, Value};
use super::SyntaxError;
use crate::{Operator, ParseError};

/// Parses `text` following the grammar in the module documentation.
pub(crate) fn parse(text: &str) -> Result<Syntax, ParseError> {
    let tokens = tokenize(text)?;
    let mut parser = Parser {
        tokens: &tokens,
        position: 0,
    };
    parser.condition()
}

struct Parser<'a> {
    /// Never empty: the lexer always ends it with [`TokenKind::End`].
    tokens: &'a [Token],
    position: usize,
}

impl Parser<'_> {
    fn peek(&self) -> &Token {
        // `position` never moves past the final End token, see `advance`.
        &self.tokens[self.position]
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if token.kind != TokenKind::End {
            self.position += 1;
        }
        token
    }

    fn unexpected(&self, expected: &'static str) -> ParseError {
        let token = self.peek();
        ParseError::new(
            token.column,
            SyntaxError::Expected {
                expected,
                found: token.kind.describe(),
            },
        )
    }

    fn condition(&mut self) -> Result<Syntax, ParseError> {
        if self.peek().kind == TokenKind::End {
            return Err(ParseError::new(1, SyntaxError::Empty));
        }
        let call = self.call()?;
        let comparison = match self.peek().kind {
            TokenKind::Operator(operator) => {
                let operator_column = self.advance().column;
                Some(self.comparison(operator, operator_column)?)
            }
            _ => None,
        };
        if self.peek().kind != TokenKind::End {
            return Err(if comparison.is_some() {
                self.unexpected("the end of the condition")
            } else {
                self.unexpected("a comparison such as >= 0.85 or the end of the condition")
            });
        }
        Ok(Syntax { call, comparison })
    }

    fn call(&mut self) -> Result<Call, ParseError> {
        let TokenKind::Word(name) = self.peek().kind.clone() else {
            return Err(self.unexpected("a function such as equal(tax_id)"));
        };
        let name_column = self.advance().column;
        if self.peek().kind != TokenKind::Open {
            return Err(self.unexpected("\"(\" after the function name"));
        }
        self.advance();

        let mut arguments = Vec::new();
        if self.peek().kind == TokenKind::Close {
            let close_column = self.advance().column;
            return Ok(Call {
                name,
                name_column,
                arguments,
                close_column,
            });
        }
        loop {
            arguments.push(self.argument()?);
            match self.peek().kind {
                TokenKind::Comma => {
                    self.advance();
                }
                TokenKind::Close => {
                    let close_column = self.advance().column;
                    return Ok(Call {
                        name,
                        name_column,
                        arguments,
                        close_column,
                    });
                }
                _ => return Err(self.unexpected("\",\" or \")\"")),
            }
        }
    }

    fn argument(&mut self) -> Result<Argument, ParseError> {
        let value = match self.peek().kind.clone() {
            TokenKind::Word(word) => Value::Word(word),
            TokenKind::Number(number, text) => Value::Number(number, text),
            TokenKind::Text(text) => Value::Text(text),
            _ => return Err(self.unexpected("an argument")),
        };
        let column = self.advance().column;
        Ok(Argument { value, column })
    }

    fn comparison(
        &mut self,
        operator: Operator,
        operator_column: usize,
    ) -> Result<Comparison, ParseError> {
        let TokenKind::Number(value, _) = self.peek().kind else {
            return Err(self.unexpected("a number"));
        };
        let value_column = self.advance().column;
        Ok(Comparison {
            operator,
            operator_column,
            value,
            value_column,
        })
    }
}
