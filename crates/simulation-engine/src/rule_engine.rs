use crate::rules::{AreaRange, RuleAction, RuleKind, SimulationRule};
use modbus_core::{registers::RegisterStore, types::DataArea};
use thiserror::Error;

#[derive(Debug, Clone, Default)]
struct FormulaContext {
    source: f64,
    target: f64,
    index: f64,
    time_ms: f64,
    write_value: f64,
    random_seed: Option<u64>,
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuleContext {
    pub time_ms: u64,
    pub write_value: Option<i64>,
    pub random_seed: Option<u64>,
}

impl RuleContext {
    pub fn manual() -> Self {
        Self {
            random_seed: Some(0),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleExecution {
    pub writes: Vec<RuleWrite>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleWrite {
    pub area: DataArea,
    pub address: u16,
    pub value: i64,
}

#[derive(Debug, Error, PartialEq)]
pub enum RuleExecutionError {
    #[error("fault actions are not supported by value rule evaluation")]
    FaultActionUnsupported,
    #[error("random integer min must be less than or equal to max")]
    InvalidRandomRange,
    #[error("mapping source and target quantities must match")]
    MappingQuantityMismatch,
    #[error("address range exceeds data area bounds")]
    AddressRangeOutOfBounds,
    #[error(transparent)]
    Formula(#[from] FormulaError),
}

pub fn apply_rule(
    store: &mut RegisterStore,
    rule: &SimulationRule,
    context: RuleContext,
) -> Result<RuleExecution, RuleExecutionError> {
    let mut execution = RuleExecution::default();
    if !rule.enabled {
        return Ok(execution);
    }

    match &rule.kind {
        RuleKind::Value { target } => {
            ensure_range_in_bounds(target)?;
            apply_value_range(store, target, None, &rule.action, context, &mut execution)?;
        }
        RuleKind::Mapping { source, target } => {
            ensure_range_in_bounds(source)?;
            ensure_range_in_bounds(target)?;
            if source.quantity != target.quantity {
                return Err(RuleExecutionError::MappingQuantityMismatch);
            }
            apply_value_range(
                store,
                target,
                Some(*source),
                &rule.action,
                context,
                &mut execution,
            )?;
        }
        RuleKind::Fault => return Err(RuleExecutionError::FaultActionUnsupported),
    }

    Ok(execution)
}

fn apply_value_range(
    store: &mut RegisterStore,
    target: &AreaRange,
    source: Option<AreaRange>,
    action: &RuleAction,
    context: RuleContext,
    execution: &mut RuleExecution,
) -> Result<(), RuleExecutionError> {
    if matches!(action, RuleAction::Fault { .. }) {
        return Err(RuleExecutionError::FaultActionUnsupported);
    }

    for index in 0..target.quantity {
        let target_address = target.start + index;
        let source_value = source
            .map(|source| read_value(store, source.area, source.start + index))
            .unwrap_or_else(|| read_value(store, target.area, target_address));
        let target_value = read_value(store, target.area, target_address);
        let next = evaluate_action(action, source_value, target_value, index, context)?;
        let written = write_value(store, target.area, target_address, next);
        execution.writes.push(RuleWrite {
            area: target.area,
            address: target_address,
            value: written,
        });
    }

    Ok(())
}

fn evaluate_action(
    action: &RuleAction,
    source: i64,
    target: i64,
    index: u16,
    context: RuleContext,
) -> Result<i64, RuleExecutionError> {
    match action {
        RuleAction::Fixed { value } => Ok(*value),
        RuleAction::RandomInteger { min, max } => random_integer(*min, *max, index, context),
        RuleAction::Increment { step } => Ok(target.saturating_add(*step)),
        RuleAction::Decrement { step } => Ok(target.saturating_sub(*step)),
        RuleAction::Toggle => Ok(if target == 0 { 1 } else { 0 }),
        RuleAction::Copy => Ok(source),
        RuleAction::ScaleOffset { scale, offset } => {
            Ok((source as f64 * scale + offset).round() as i64)
        }
        RuleAction::Formula { expression } => {
            let formula_context = FormulaContext {
                source: source as f64,
                target: target as f64,
                index: f64::from(index),
                time_ms: context.time_ms as f64,
                write_value: context.write_value.unwrap_or(0) as f64,
                random_seed: context
                    .random_seed
                    .map(|seed| seed.wrapping_add(u64::from(index))),
            };
            Ok(evaluate_formula(expression, &formula_context)?.round() as i64)
        }
        RuleAction::Fault { .. } => Err(RuleExecutionError::FaultActionUnsupported),
    }
}

fn read_value(store: &RegisterStore, area: DataArea, address: u16) -> i64 {
    match area {
        DataArea::Coils | DataArea::DiscreteInputs => {
            i64::from(store.read_bit(area, address).unwrap_or(false))
        }
        DataArea::InputRegisters | DataArea::HoldingRegisters => {
            i64::from(store.read_register(area, address).unwrap_or(0))
        }
    }
}

fn write_value(store: &mut RegisterStore, area: DataArea, address: u16, value: i64) -> i64 {
    match area {
        DataArea::Coils | DataArea::DiscreteInputs => {
            let normalized = value != 0;
            store.set_bit(area, address, normalized);
            i64::from(normalized)
        }
        DataArea::InputRegisters | DataArea::HoldingRegisters => {
            let clamped = value.clamp(0, i64::from(u16::MAX)) as u16;
            store.set_register(area, address, clamped);
            i64::from(clamped)
        }
    }
}

fn random_integer(
    min: i64,
    max: i64,
    index: u16,
    context: RuleContext,
) -> Result<i64, RuleExecutionError> {
    if min > max {
        return Err(RuleExecutionError::InvalidRandomRange);
    }
    let span = (max - min + 1) as u64;
    let seed = context
        .random_seed
        .unwrap_or(context.time_ms)
        .wrapping_add(u64::from(index));
    Ok(min + (splitmix64(seed) % span) as i64)
}

fn splitmix64(seed: u64) -> u64 {
    let mut value = seed ^ 0x9E37_79B9_7F4A_7C15;
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

fn ensure_range_in_bounds(range: &AreaRange) -> Result<(), RuleExecutionError> {
    if range.quantity == 0 {
        return Ok(());
    }
    let end = u32::from(range.start) + u32::from(range.quantity);
    if end > 65_536 {
        Err(RuleExecutionError::AddressRangeOutOfBounds)
    } else {
        Ok(())
    }
}

fn evaluate_formula(expression: &str, context: &FormulaContext) -> Result<f64, FormulaError> {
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
                ' ' | '\t' | '\r' | '\n' => self.advance_char(),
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
    (splitmix64(seed) as f64) / (u64::MAX as f64)
}

#[cfg(test)]
mod tests {
    use super::{RuleContext, apply_rule};
    use crate::rules::{AreaRange, RuleAction, SimulationRule};
    use modbus_core::{registers::RegisterStore, types::DataArea};

    #[test]
    fn copy_mapping_updates_input_register_from_holding_register() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 10, 123);
        let rule = SimulationRule::mapping(
            "mirror",
            AreaRange::new(DataArea::HoldingRegisters, 10, 1),
            AreaRange::new(DataArea::InputRegisters, 20, 1),
            RuleAction::Copy,
        );

        apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert_eq!(store.read_register(DataArea::InputRegisters, 20), Some(123));
    }

    #[test]
    fn formula_mapping_can_scale_source_value() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 10, 12);
        let rule = SimulationRule::mapping(
            "scale",
            AreaRange::new(DataArea::HoldingRegisters, 10, 1),
            AreaRange::new(DataArea::InputRegisters, 20, 1),
            RuleAction::Formula {
                expression: "clamp(source * 10 + 5, 0, 65535)".into(),
            },
        );

        apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert_eq!(store.read_register(DataArea::InputRegisters, 20), Some(125));
    }

    #[test]
    fn mapping_from_register_to_bit_normalizes_nonzero_to_true() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 2, 7);
        let rule = SimulationRule::mapping(
            "nonzero to bit",
            AreaRange::new(DataArea::HoldingRegisters, 2, 1),
            AreaRange::new(DataArea::DiscreteInputs, 3, 1),
            RuleAction::Copy,
        );

        apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert_eq!(store.read_bit(DataArea::DiscreteInputs, 3), Some(true));
    }

    #[test]
    fn value_increment_clamps_register_to_u16_range() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::InputRegisters, 4, u16::MAX);
        let rule = SimulationRule {
            kind: crate::rules::RuleKind::Value {
                target: AreaRange::new(DataArea::InputRegisters, 4, 1),
            },
            action: RuleAction::Increment { step: 10 },
            ..SimulationRule::mapping(
                "increment",
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                AreaRange::new(DataArea::InputRegisters, 4, 1),
                RuleAction::Copy,
            )
        };

        apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert_eq!(
            store.read_register(DataArea::InputRegisters, 4),
            Some(u16::MAX)
        );
    }

    #[test]
    fn value_actions_support_fixed_decrement_toggle_and_random_integer() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 5, 3);

        apply_rule(
            &mut store,
            &value_rule(
                AreaRange::new(DataArea::DiscreteInputs, 1, 1),
                RuleAction::Fixed { value: 9 },
            ),
            RuleContext::manual(),
        )
        .unwrap();
        apply_rule(
            &mut store,
            &value_rule(
                AreaRange::new(DataArea::HoldingRegisters, 5, 1),
                RuleAction::Decrement { step: 10 },
            ),
            RuleContext::manual(),
        )
        .unwrap();
        apply_rule(
            &mut store,
            &value_rule(AreaRange::new(DataArea::Coils, 2, 1), RuleAction::Toggle),
            RuleContext::manual(),
        )
        .unwrap();
        apply_rule(
            &mut store,
            &value_rule(
                AreaRange::new(DataArea::InputRegisters, 6, 1),
                RuleAction::RandomInteger { min: 10, max: 20 },
            ),
            RuleContext {
                random_seed: Some(42),
                ..RuleContext::manual()
            },
        )
        .unwrap();

        assert_eq!(store.read_bit(DataArea::DiscreteInputs, 1), Some(true));
        assert_eq!(store.read_register(DataArea::HoldingRegisters, 5), Some(0));
        assert_eq!(store.read_bit(DataArea::Coils, 2), Some(true));
        assert!((10..=20).contains(&store.read_register(DataArea::InputRegisters, 6).unwrap()));
    }

    #[test]
    fn scale_offset_mapping_clamps_register_output() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 10, 40_000);
        let rule = SimulationRule::mapping(
            "scale",
            AreaRange::new(DataArea::HoldingRegisters, 10, 1),
            AreaRange::new(DataArea::InputRegisters, 20, 1),
            RuleAction::ScaleOffset {
                scale: 2.0,
                offset: 10.0,
            },
        );

        apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert_eq!(
            store.read_register(DataArea::InputRegisters, 20),
            Some(u16::MAX)
        );
    }

    fn value_rule(target: AreaRange, action: RuleAction) -> SimulationRule {
        SimulationRule {
            kind: crate::rules::RuleKind::Value { target },
            action,
            ..SimulationRule::mapping(
                "value",
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                target,
                RuleAction::Copy,
            )
        }
    }
}
