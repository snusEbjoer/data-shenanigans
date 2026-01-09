use chrono::NaiveDate;

use crate::interpreter::parser::Expression;

#[derive(Clone, Debug)]
pub enum Type {
    Str(String),
    Int(i32),
    Float(f32),
    Date(NaiveDate),
    Empty,
}

impl Type {
    pub fn to_expr(&self) -> Expression {
        match self {
            Type::Str(s) => Expression::String(s.clone()),
            Type::Int(i) => Expression::Number(*i as f64),
            Type::Float(f) => Expression::Number(*f as f64),
            Type::Date(d) => Expression::String(d.to_string()),
            Type::Empty => Expression::String("".to_string()),
        }
    }

    pub fn new(s: &str) -> Type {
        if let Ok(i) = s.parse::<i32>() {
            return Type::Int(i);
        }

        if let Ok(f) = s.parse::<f32>() {
            return Type::Float(f);
        }

        if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
            return Type::Date(d);
        }

        if s.is_empty() {
            return Type::Empty;
        }

        Type::Str(s.to_string())
    }
}

impl ToString for Type {
    fn to_string(&self) -> String {
        match self {
            Type::Str(s) => s.clone(),
            Type::Int(i) => i.to_string(),
            Type::Float(f) => f.to_string(),
            Type::Date(d) => d.to_string(),
            Type::Empty => "".to_string(),
        }
    }
}
