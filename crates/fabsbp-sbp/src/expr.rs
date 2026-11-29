//! Deterministic arithmetic expression evaluator for OpenSBP user variables (`&var`).

use std::collections::BTreeMap;

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ExprError {
    #[error("expression numérique vide")]
    Empty,
    #[error("caractère inattendu '{0}' dans l'expression")]
    UnexpectedChar(char),
    #[error("jeton inattendu '{0}' dans l'expression")]
    UnexpectedToken(String),
    #[error("parenthèse fermante ')' manquante")]
    MissingClosingParen,
    #[error("variable utilisateur '&{0}' non définie")]
    UndefinedVariable(String),
    #[error("division par zéro dans l'expression")]
    DivisionByZero,
    #[error("nombre invalide '{0}'")]
    InvalidNumber(String),
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Var(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
}

fn tokenize(input: &str) -> Result<Vec<Token>, ExprError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        match c {
            '+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            '*' => {
                tokens.push(Token::Star);
                i += 1;
            }
            '/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            '&' => {
                i += 1;
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                if i == start {
                    return Err(ExprError::UnexpectedChar('&'));
                }
                let name: String = chars[start..i].iter().collect();
                tokens.push(Token::Var(name.to_ascii_uppercase()));
            }
            '0'..='9' | '.' => {
                let start = i;
                let mut seen_dot = c == '.';
                i += 1;
                while i < chars.len() {
                    if chars[i].is_ascii_digit() {
                        i += 1;
                    } else if chars[i] == '.' && !seen_dot {
                        seen_dot = true;
                        i += 1;
                    } else {
                        break;
                    }
                }
                let raw: String = chars[start..i].iter().collect();
                let val = raw
                    .parse::<f64>()
                    .map_err(|_| ExprError::InvalidNumber(raw.clone()))?;
                tokens.push(Token::Number(val));
            }
            other => return Err(ExprError::UnexpectedChar(other)),
        }
    }

    Ok(tokens)
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    vars: &'a BTreeMap<String, f64>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn parse_add_sub(&mut self) -> Result<f64, ExprError> {
        let mut lhs = self.parse_mul_div()?;
        loop {
            match self.peek() {
                Some(Token::Plus) => {
                    self.pos += 1;
                    lhs += self.parse_mul_div()?;
                }
                Some(Token::Minus) => {
                    self.pos += 1;
                    lhs -= self.parse_mul_div()?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_mul_div(&mut self) -> Result<f64, ExprError> {
        let mut lhs = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(Token::Star) => {
                    self.pos += 1;
                    lhs *= self.parse_unary()?;
                }
                Some(Token::Slash) => {
                    self.pos += 1;
                    let rhs = self.parse_unary()?;
                    if rhs.abs() < f64::EPSILON {
                        return Err(ExprError::DivisionByZero);
                    }
                    lhs /= rhs;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<f64, ExprError> {
        match self.peek() {
            Some(Token::Plus) => {
                self.pos += 1;
                self.parse_unary()
            }
            Some(Token::Minus) => {
                self.pos += 1;
                Ok(-self.parse_unary()?)
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<f64, ExprError> {
        match self.peek().cloned() {
            Some(Token::Number(n)) => {
                self.pos += 1;
                Ok(n)
            }
            Some(Token::Var(name)) => {
                self.pos += 1;
                self.vars
                    .get(&name)
                    .copied()
                    .ok_or(ExprError::UndefinedVariable(name))
            }
            Some(Token::LParen) => {
                self.pos += 1;
                let inner = self.parse_add_sub()?;
                if self.peek() != Some(&Token::RParen) {
                    return Err(ExprError::MissingClosingParen);
                }
                self.pos += 1;
                Ok(inner)
            }
            Some(other) => Err(ExprError::UnexpectedToken(format!("{other:?}"))),
            None => Err(ExprError::Empty),
        }
    }
}

/// Evaluates an OpenSBP arithmetic expression against the current user variables.
pub fn eval_expr(input: &str, vars: &BTreeMap<String, f64>) -> Result<f64, ExprError> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err(ExprError::Empty);
    }
    let mut parser = Parser {
        tokens: &tokens,
        pos: 0,
        vars,
    };
    let value = parser.parse_add_sub()?;
    if parser.pos < tokens.len() {
        return Err(ExprError::UnexpectedToken(format!(
            "{:?}",
            tokens[parser.pos]
        )));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_precedence_parentheses_and_variables() {
        let mut vars = BTreeMap::new();
        vars.insert("SAFEZ".to_string(), 15.0);
        vars.insert("DEPTH".to_string(), 6.0);
        let result = eval_expr("(&safez - &DEPTH / 2) * 2 + -1.5", &vars).expect("eval");
        assert!((result - 22.5).abs() < 1e-9);
    }

    #[test]
    fn rejects_undefined_variable_and_zero_division() {
        let vars = BTreeMap::new();
        assert_eq!(
            eval_expr("&missing + 1", &vars),
            Err(ExprError::UndefinedVariable("MISSING".to_string()))
        );
        assert_eq!(
            eval_expr("10 / (2 - 2)", &vars),
            Err(ExprError::DivisionByZero)
        );
    }
}
