use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, PartialEq, Clone)]
pub enum Lexem {
    Number(f64),
    String(String),
    ColIdentifier(String),
    Take,
    Where,
    GroupBy,
    Fn(String),
    LPar,
    RPar,
    Comma,
    EOF,
    True,
    False,

    BANG,
    SLASH,
    STAR,
    MINUS,
    PLUS,
    GT,
    GTE,
    LT,
    LTE,
    EQ,
    NEQ,
    AND,
    OR,
}

pub fn lex(input: &str) -> Result<Vec<Lexem>, String> {
    let mut res = Vec::new();
    let mut iter = input.chars().peekable();

    while let Some(curr) = iter.peek() {
        match curr {
            curr if curr.is_whitespace() => {
                iter.next();
            }
            curr if is_operator(*curr) => {
                res.push(read_operator(&mut iter)?);
            }
            curr if curr.is_alphanumeric() => {
                res.push(read_identifier(&mut iter));
            }
            '(' => {
                res.push(Lexem::LPar);
                iter.next();
            }
            ')' => {
                res.push(Lexem::RPar);
                iter.next();
            }
            ',' => {
                res.push(Lexem::Comma);
                iter.next();
            }
            '*' => {
                res.push(Lexem::STAR);
                iter.next();
            }
            '-' => {
                res.push(Lexem::MINUS);
                iter.next();
            }
            '+' => {
                res.push(Lexem::PLUS);
                iter.next();
            }
            '/' => {
                res.push(Lexem::SLASH);
                iter.next();
            }
            '"' | '\'' => {
                iter.next();
                res.push(read_string(&mut iter));
            }
            _ => {
                return Err(format!("Unexpected char: {}", curr));
            }
        }
    }

    Ok(res)
}

fn read_identifier(input: &mut Peekable<Chars<'_>>) -> Lexem {
    let mut identifier = String::new();

    while let Some(curr) = input.peek()
        && (curr.is_alphanumeric() || *curr == '_')
    {
        identifier.push(input.next().unwrap());
    }

    match identifier.as_str() {
        "take" => Lexem::Take,
        "where" => Lexem::Where,
        "group_by" => Lexem::GroupBy,
        "sum" | "max" | "min" | "avg" => Lexem::Fn(identifier),
        "true" => Lexem::True,
        "false" => Lexem::False,
        _ => to_number_or_col_name(identifier),
    }
}

fn to_number_or_col_name(string: String) -> Lexem {
    match string.parse::<f64>() {
        Ok(number) => Lexem::Number(number),
        Err(_) => Lexem::ColIdentifier(string),
    }
}

fn read_string(input: &mut Peekable<Chars<'_>>) -> Lexem {
    let mut string = String::new();

    while let Some(next) = input.next()
        && (next != '"' && next != '\'')
    {
        string.push(next);
    }

    Lexem::String(string)
}

fn read_operator(input: &mut Peekable<Chars<'_>>) -> Result<Lexem, String> {
    let mut string = String::new();

    while let Some(curr) = input.peek()
        && is_operator(*curr)
    {
        string.push(input.next().unwrap());
    }

    match string.as_str() {
        "!" => Ok(Lexem::BANG),
        ">" => Ok(Lexem::GT),
        "<" => Ok(Lexem::LT),
        "==" => Ok(Lexem::EQ),
        "!=" => Ok(Lexem::NEQ),
        ">=" => Ok(Lexem::GTE),
        "<=" => Ok(Lexem::LTE),
        "&&" => Ok(Lexem::AND),
        "||" => Ok(Lexem::OR),
        _ => Err(format!("Unexpected operator: {}", string)),
    }
}

fn is_operator(c: char) -> bool {
    c == '=' || c == '!' || c == '>' || c == '<' || c == '&' || c == '|'
}

impl ToString for Lexem {
    fn to_string(&self) -> String {
        match self {
            Lexem::Number(n) => n.to_string(),
            Lexem::String(s) => format!("\"{s}\""),
            Lexem::ColIdentifier(i) => i.to_string(),
            Lexem::Take => "take".to_string(),
            Lexem::Where => "where".to_string(),
            Lexem::GroupBy => "group_by".to_string(),
            Lexem::Fn(fn_name) => fn_name.to_string(),
            Lexem::LPar => "(".to_string(),
            Lexem::RPar => ")".to_string(),
            Lexem::Comma => ",".to_string(),
            Lexem::EOF => "EOF".to_string(),
            Lexem::True => "true".to_string(),
            Lexem::False => "false".to_string(),
            Lexem::BANG => "!".to_string(),
            Lexem::SLASH => "/".to_string(),
            Lexem::STAR => "*".to_string(),
            Lexem::MINUS => "-".to_string(),
            Lexem::PLUS => "+".to_string(),
            Lexem::GT => ">".to_string(),
            Lexem::GTE => ">=".to_string(),
            Lexem::LT => "<".to_string(),
            Lexem::LTE => "<=".to_string(),
            Lexem::EQ => "==".to_string(),
            Lexem::NEQ => "!=".to_string(),
            Lexem::AND => "&&".to_string(),
            Lexem::OR => "||".to_string(),
        }
    }
}

#[cfg(test)]
mod lexer_test {
    use super::*;

    #[test]
    fn test_lexer() {
        let _ = lex(
            "take sum(col),col2,col3, 1+2+3 where !(col == '78' || col == 52) && col2 > 52 group_by col,col2",
        ).unwrap();
    }
}
