use modbus_core::{registers::RegisterStore, types::DataArea};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Rule {
    IncrementHoldingRegister { address: u16, step: u16 },
}

pub fn apply_rule(store: &mut RegisterStore, rule: &Rule) {
    match rule {
        Rule::IncrementHoldingRegister { address, step } => {
            let current = store
                .read_register(DataArea::HoldingRegisters, *address)
                .unwrap_or(0);
            let next = current.wrapping_add(*step);
            store.write_register(DataArea::HoldingRegisters, *address, next);
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FormulaContext {
    pub source: f64,
    pub target: f64,
    pub index: f64,
    pub time_ms: f64,
    pub write_value: f64,
    pub random_seed: Option<u64>,
}

#[derive(Debug, Error, PartialEq)]
pub enum FormulaError {
    #[error("unexpected token")]
    UnexpectedToken,
    #[error("unknown identifier {0}")]
    UnknownIdentifier(String),
    #[error("unknown function {0}")]
    UnknownFunction(String),
    #[error("function {name} expected {expected} arguments but got {actual}")]
    WrongArity {
        name: String,
        expected: usize,
        actual: usize,
    },
    #[error("division by zero")]
    DivisionByZero,
    #[error("invalid random range")]
    InvalidRandomRange,
    #[error("invalid clamp range")]
    InvalidClampRange,
    #[error("trailing input")]
    TrailingInput,
}

pub fn evaluate_formula(expression: &str, context: &FormulaContext) -> Result<f64, FormulaError> {
    let tokens = Lexer::new(expression).tokenize()?;
    let mut parser = Parser { tokens, at: 0 };
    let value = parser.parse_comparison(context)?;
    if parser.peek() != &Token::End {
        return Err(FormulaError::TrailingInput);
    }
    Ok(value)
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Comma,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,
    EqualEqual,
    BangEqual,
    End,
}

struct Lexer<'a> {
    input: &'a str,
    at: usize,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, at: 0 }
    }

    fn tokenize(mut self) -> Result<Vec<Token>, FormulaError> {
        let mut tokens = Vec::new();
        while let Some(ch) = self.peek_char() {
            match ch {
                ' ' | '\t' | '\r' | '\n' => {
                    self.advance_char();
                }
                '0'..='9' | '.' => tokens.push(self.number()?),
                'a'..='z' | 'A'..='Z' | '_' => tokens.push(self.ident()),
                '+' => {
                    self.advance_char();
                    tokens.push(Token::Plus);
                }
                '-' => {
                    self.advance_char();
                    tokens.push(Token::Minus);
                }
                '*' => {
                    self.advance_char();
                    tokens.push(Token::Star);
                }
                '/' => {
                    self.advance_char();
                    tokens.push(Token::Slash);
                }
                '(' => {
                    self.advance_char();
                    tokens.push(Token::LParen);
                }
                ')' => {
                    self.advance_char();
                    tokens.push(Token::RParen);
                }
                ',' => {
                    self.advance_char();
                    tokens.push(Token::Comma);
                }
                '>' => {
                    self.advance_char();
                    tokens.push(if self.match_char('=') {
                        Token::GreaterEqual
                    } else {
                        Token::Greater
                    });
                }
                '<' => {
                    self.advance_char();
                    tokens.push(if self.match_char('=') {
                        Token::LessEqual
                    } else {
                        Token::Less
                    });
                }
                '=' => {
                    self.advance_char();
                    if !self.match_char('=') {
                        return Err(FormulaError::UnexpectedToken);
                    }
                    tokens.push(Token::EqualEqual);
                }
                '!' => {
                    self.advance_char();
                    if !self.match_char('=') {
                        return Err(FormulaError::UnexpectedToken);
                    }
                    tokens.push(Token::BangEqual);
                }
                _ => return Err(FormulaError::UnexpectedToken),
            }
        }
        tokens.push(Token::End);
        Ok(tokens)
    }

    fn number(&mut self) -> Result<Token, FormulaError> {
        let start = self.at;
        let mut saw_digit = false;
        while matches!(self.peek_char(), Some('0'..='9')) {
            saw_digit = true;
            self.advance_char();
        }
        if self.peek_char() == Some('.') {
            self.advance_char();
            while matches!(self.peek_char(), Some('0'..='9')) {
                saw_digit = true;
                self.advance_char();
            }
        }
        if !saw_digit {
            return Err(FormulaError::UnexpectedToken);
        }
        let value = self.input[start..self.at]
            .parse()
            .map_err(|_| FormulaError::UnexpectedToken)?;
        Ok(Token::Number(value))
    }

    fn ident(&mut self) -> Token {
        let start = self.at;
        while matches!(
            self.peek_char(),
            Some('a'..='z' | 'A'..='Z' | '0'..='9' | '_')
        ) {
            self.advance_char();
        }
        Token::Ident(self.input[start..self.at].to_string())
    }

    fn peek_char(&self) -> Option<char> {
        self.input[self.at..].chars().next()
    }

    fn advance_char(&mut self) {
        if let Some(ch) = self.peek_char() {
            self.at += ch.len_utf8();
        }
    }

    fn match_char(&mut self, expected: char) -> bool {
        if self.peek_char() == Some(expected) {
            self.advance_char();
            true
        } else {
            false
        }
    }
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn parse_comparison(&mut self, context: &FormulaContext) -> Result<f64, FormulaError> {
        let mut left = self.parse_additive(context)?;
        loop {
            let op = self.peek().clone();
            let compare = match op {
                Token::Greater => |a: f64, b: f64| a > b,
                Token::GreaterEqual => |a: f64, b: f64| a >= b,
                Token::Less => |a: f64, b: f64| a < b,
                Token::LessEqual => |a: f64, b: f64| a <= b,
                Token::EqualEqual => |a: f64, b: f64| (a - b).abs() <= f64::EPSILON,
                Token::BangEqual => |a: f64, b: f64| (a - b).abs() > f64::EPSILON,
                _ => break,
            };
            self.advance();
            let right = self.parse_additive(context)?;
            left = if compare(left, right) { 1.0 } else { 0.0 };
        }
        Ok(left)
    }

    fn parse_additive(&mut self, context: &FormulaContext) -> Result<f64, FormulaError> {
        let mut value = self.parse_multiplicative(context)?;
        loop {
            match self.peek() {
                Token::Plus => {
                    self.advance();
                    value += self.parse_multiplicative(context)?;
                }
                Token::Minus => {
                    self.advance();
                    value -= self.parse_multiplicative(context)?;
                }
                _ => return Ok(value),
            }
        }
    }

    fn parse_multiplicative(&mut self, context: &FormulaContext) -> Result<f64, FormulaError> {
        let mut value = self.parse_unary(context)?;
        loop {
            match self.peek() {
                Token::Star => {
                    self.advance();
                    value *= self.parse_unary(context)?;
                }
                Token::Slash => {
                    self.advance();
                    let divisor = self.parse_unary(context)?;
                    if divisor == 0.0 {
                        return Err(FormulaError::DivisionByZero);
                    }
                    value /= divisor;
                }
                _ => return Ok(value),
            }
        }
    }

    fn parse_unary(&mut self, context: &FormulaContext) -> Result<f64, FormulaError> {
        match self.peek() {
            Token::Minus => {
                self.advance();
                Ok(-self.parse_unary(context)?)
            }
            Token::Plus => {
                self.advance();
                self.parse_unary(context)
            }
            _ => self.parse_primary(context),
        }
    }

    fn parse_primary(&mut self, context: &FormulaContext) -> Result<f64, FormulaError> {
        match self.advance().clone() {
            Token::Number(value) => Ok(value),
            Token::Ident(name) => {
                if self.peek() == &Token::LParen {
                    self.advance();
                    let args = self.parse_arguments(context)?;
                    call_function(&name, args, context)
                } else {
                    identifier_value(&name, context)
                }
            }
            Token::LParen => {
                let value = self.parse_comparison(context)?;
                if self.advance() != &Token::RParen {
                    return Err(FormulaError::UnexpectedToken);
                }
                Ok(value)
            }
            _ => Err(FormulaError::UnexpectedToken),
        }
    }

    fn parse_arguments(&mut self, context: &FormulaContext) -> Result<Vec<f64>, FormulaError> {
        let mut args = Vec::new();
        if self.peek() == &Token::RParen {
            self.advance();
            return Ok(args);
        }
        loop {
            args.push(self.parse_comparison(context)?);
            match self.advance() {
                Token::Comma => {}
                Token::RParen => return Ok(args),
                _ => return Err(FormulaError::UnexpectedToken),
            }
        }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.at).unwrap_or(&Token::End)
    }

    fn advance(&mut self) -> &Token {
        let current = self.at;
        if self.at < self.tokens.len() {
            self.at += 1;
        }
        self.tokens.get(current).unwrap_or(&Token::End)
    }
}

fn identifier_value(name: &str, context: &FormulaContext) -> Result<f64, FormulaError> {
    match name {
        "source" => Ok(context.source),
        "target" => Ok(context.target),
        "index" => Ok(context.index),
        "timeMs" => Ok(context.time_ms),
        "writeValue" => Ok(context.write_value),
        _ => Err(FormulaError::UnknownIdentifier(name.to_string())),
    }
}

fn call_function(
    name: &str,
    args: Vec<f64>,
    context: &FormulaContext,
) -> Result<f64, FormulaError> {
    match name {
        "min" => {
            expect_arity(name, &args, 2)?;
            Ok(args[0].min(args[1]))
        }
        "max" => {
            expect_arity(name, &args, 2)?;
            Ok(args[0].max(args[1]))
        }
        "clamp" => {
            expect_arity(name, &args, 3)?;
            if args[1] > args[2] {
                return Err(FormulaError::InvalidClampRange);
            }
            Ok(args[0].clamp(args[1], args[2]))
        }
        "round" => {
            expect_arity(name, &args, 1)?;
            Ok(args[0].round())
        }
        "random" => {
            expect_arity(name, &args, 2)?;
            if args[0] > args[1] {
                return Err(FormulaError::InvalidRandomRange);
            }
            Ok(args[0] + random_unit(context.random_seed.unwrap_or(0)) * (args[1] - args[0]))
        }
        _ => Err(FormulaError::UnknownFunction(name.to_string())),
    }
}

fn expect_arity(name: &str, args: &[f64], expected: usize) -> Result<(), FormulaError> {
    if args.len() == expected {
        Ok(())
    } else {
        Err(FormulaError::WrongArity {
            name: name.to_string(),
            expected,
            actual: args.len(),
        })
    }
}

fn random_unit(seed: u64) -> f64 {
    let mut value = seed ^ 0x9E37_79B9_7F4A_7C15;
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^= value >> 31;
    (value as f64) / (u64::MAX as f64)
}

#[cfg(test)]
mod tests {
    use super::{FormulaContext, Rule, apply_rule, evaluate_formula};
    use modbus_core::{registers::RegisterStore, types::DataArea};

    #[test]
    fn increments_holding_register() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 3, 10);

        apply_rule(
            &mut store,
            &Rule::IncrementHoldingRegister {
                address: 3,
                step: 2,
            },
        );

        assert_eq!(store.read_register(DataArea::HoldingRegisters, 3), Some(12));
    }

    #[test]
    fn wraps_holding_register_increment() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 4, u16::MAX);

        apply_rule(
            &mut store,
            &Rule::IncrementHoldingRegister {
                address: 4,
                step: 1,
            },
        );

        assert_eq!(store.read_register(DataArea::HoldingRegisters, 4), Some(0));
    }

    #[test]
    fn formula_evaluator_supports_arithmetic_helpers_and_comparisons() {
        let mut context = FormulaContext::default();
        context.source = 12.0;
        context.target = 7.0;
        context.index = 2.0;

        assert_eq!(
            evaluate_formula("clamp(source * 10 + max(target, index), 0, 200)", &context).unwrap(),
            127.0
        );
        assert_eq!(evaluate_formula("source >= target", &context).unwrap(), 1.0);
        assert_eq!(evaluate_formula("round(2.6)", &context).unwrap(), 3.0);
        context.time_ms = 100.0;
        context.write_value = 23.0;
        assert_eq!(
            evaluate_formula("timeMs + writeValue", &context).unwrap(),
            123.0
        );
    }

    #[test]
    fn formula_evaluator_rejects_unknown_identifiers_and_functions() {
        let context = FormulaContext::default();

        assert!(evaluate_formula("source + process", &context).is_err());
        assert!(evaluate_formula("sqrt(source)", &context).is_err());
    }

    #[test]
    fn formula_evaluator_can_use_deterministic_random() {
        let mut context = FormulaContext::default();
        context.random_seed = Some(4);

        let first = evaluate_formula("random(10, 20)", &context).unwrap();
        let second = evaluate_formula("random(10, 20)", &context).unwrap();

        assert_eq!(first, second);
        assert!((10.0..=20.0).contains(&first));
    }
}
