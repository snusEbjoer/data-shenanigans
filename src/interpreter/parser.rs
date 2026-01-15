use crate::interpreter::lexer::{Lexem, lex};

#[derive(Debug)]
pub enum ParsingError {
    InvalidSyntax,
    UnexpectedSymbol(Lexem),
    ExpectedSymbol(Lexem),
    UnexpectedEOF,
}

#[derive(Debug, Clone)]
pub enum Expression {
    Number(f64),
    String(String),
    Boolean(bool),
    Identifier(String),
    Fn {
        name: String,
        args: Vec<Expression>,
        values: Vec<Expression>,
    },
    Binary {
        op: Lexem,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    Unary {
        op: Lexem,
        right: Box<Expression>,
    },
    Take {
        cols: Vec<Expression>,
        where_cond: Option<Box<Expression>>,
        group_by: Option<Vec<Expression>>,
    },
}

pub struct ExprParser {
    input: Vec<Lexem>,
    pos: usize,
}

impl ExprParser {
    pub fn new(input: &str) -> Result<Self, ParsingError> {
        let input: Vec<Lexem> = lex(input).map_err(|_| ParsingError::InvalidSyntax)?;
        Ok(ExprParser { input, pos: 0 })
    }

    pub fn parse(&mut self) -> Result<Expression, ParsingError> {
        self.expression()
    }

    fn curr(&self) -> Lexem {
        self.input.get(self.pos).unwrap_or(&Lexem::EOF).clone()
    }

    fn next(&mut self) {
        self.pos += 1;
    }

    fn expression(&mut self) -> Result<Expression, ParsingError> {
        self.take()
    }

    pub fn take(&mut self) -> Result<Expression, ParsingError> {
        let mut cols: Vec<Expression> = Vec::new();
        let mut where_cond: Option<Box<Expression>> = None;
        let mut group_by: Option<Vec<Expression>> = None;

        if let Lexem::Take = self.curr() {
            self.next();

            loop {
                let curr = self.curr();
                match curr {
                    Lexem::EOF => break,
                    Lexem::Comma => {
                        self.next();
                    }
                    Lexem::Where => {
                        self.next();
                        where_cond = Some(Box::new(self.expression()?));
                    }
                    Lexem::GroupBy => {
                        self.next();
                        group_by = Some(self.parse_till(Lexem::Comma, Lexem::EOF)?);
                    }
                    _ => {
                        cols.push(self.expression()?);
                    }
                }
            }

            return Ok(Expression::Take {
                cols,
                where_cond,
                group_by,
            });
        }

        return self.bool_term();
    }

    fn bool_term(&mut self) -> Result<Expression, ParsingError> {
        let mut expr = self.equality();
        while let Lexem::AND | Lexem::OR = self.curr() {
            let op = self.curr();
            self.next();
            expr = Ok(Expression::Binary {
                op,
                left: Box::new(expr?),
                right: Box::new(self.equality()?),
            });
        }

        return expr;
    }

    fn equality(&mut self) -> Result<Expression, ParsingError> {
        let mut expr = self.comparison();
        while let Lexem::EQ | Lexem::NEQ = self.curr() {
            let op = self.curr();
            self.next();
            expr = Ok(Expression::Binary {
                op,
                left: Box::new(expr?),
                right: Box::new(self.comparison()?),
            });
        }

        return expr;
    }

    fn comparison(&mut self) -> Result<Expression, ParsingError> {
        let mut expr = self.term();
        while let Lexem::GT | Lexem::GTE | Lexem::LT | Lexem::LTE = self.curr() {
            let op = self.curr();
            self.next();
            expr = Ok(Expression::Binary {
                op,
                left: Box::new(expr?),
                right: Box::new(self.term()?),
            });
        }

        return expr;
    }

    fn term(&mut self) -> Result<Expression, ParsingError> {
        let mut expr = self.factor();
        while let Lexem::PLUS | Lexem::MINUS = self.curr() {
            let op = self.curr();
            self.next();
            expr = Ok(Expression::Binary {
                op,
                left: Box::new(expr?),
                right: Box::new(self.factor()?),
            });
        }

        return expr;
    }

    fn factor(&mut self) -> Result<Expression, ParsingError> {
        let mut expr = self.unary();
        while let Lexem::STAR | Lexem::SLASH = self.curr() {
            let op = self.curr();
            self.next();
            expr = Ok(Expression::Binary {
                op,
                left: Box::new(expr?),
                right: Box::new(self.unary()?),
            });
        }

        return expr;
    }

    fn unary(&mut self) -> Result<Expression, ParsingError> {
        match self.curr() {
            Lexem::BANG | Lexem::MINUS => {
                let op = self.curr();
                self.next();
                Ok(Expression::Unary {
                    op,
                    right: Box::new(self.unary()?),
                })
            }
            _ => self.primary(),
        }
    }

    fn primary(&mut self) -> Result<Expression, ParsingError> {
        let val = match self.curr() {
            Lexem::Number(n) => Expression::Number(n),
            Lexem::String(s) => Expression::String(s),
            Lexem::ColIdentifier(s) => Expression::Identifier(s),
            Lexem::True => Expression::Boolean(true),
            Lexem::False => Expression::Boolean(false),
            Lexem::LPar => {
                self.next();
                let res = self.expression()?;
                if Lexem::RPar != self.curr() {
                    return Err(ParsingError::ExpectedSymbol(Lexem::RPar));
                }

                res
            }
            Lexem::Fn(name) => self.parse_fn_call(name)?,
            s => return Err(ParsingError::UnexpectedSymbol(s)),
        };
        self.next();
        Ok(val)
    }

    fn parse_fn_call(&mut self, fn_name: String) -> Result<Expression, ParsingError> {
        self.next();
        match self.curr() {
            Lexem::LPar => (),
            _ => return Err(ParsingError::ExpectedSymbol(Lexem::LPar)),
        }
        self.next();
        let args = self.parse_till(Lexem::Comma, Lexem::RPar)?;
        return Ok(Expression::Fn {
            name: fn_name,
            args: args,
            values: Vec::new(),
        });
    }

    fn parse_till(&mut self, sep: Lexem, till: Lexem) -> Result<Vec<Expression>, ParsingError> {
        let mut res = Vec::new();

        while self.curr() != till {
            if self.curr() == sep {
                self.next();
                continue;
            }

            match self.curr() {
                Lexem::EOF => {
                    if till != Lexem::EOF {
                        return Err(ParsingError::UnexpectedEOF);
                    }

                    break;
                }
                _ => res.push(self.expression()?),
            }
        }

        Ok(res)
    }
}

fn expr_vec_to_string(v: &Vec<Expression>) -> String {
    v.iter()
        .map(|e| e.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

impl ToString for Expression {
    fn to_string(&self) -> String {
        match self {
            Expression::Number(n) => n.to_string(),
            Expression::String(s) => format!("\"{s}\""),
            Expression::Boolean(b) => b.to_string(),
            Expression::Fn {
                name,
                args,
                values: _,
            } => {
                format!("({name} {})", expr_vec_to_string(args))
            }
            Expression::Binary { left, right, op } => format!(
                "({} {} {})",
                op.to_string(),
                left.to_string(),
                right.to_string()
            ),
            Expression::Unary { op, right } => {
                format!("({} {})", op.to_string(), right.to_string())
            }
            Expression::Take {
                cols,
                where_cond: None,
                group_by: None,
            } => format!("(take [{}])", expr_vec_to_string(cols)),
            Expression::Take {
                cols,
                where_cond: Some(where_cond),
                group_by: None,
            } => format!(
                "(take [{}] :where {})",
                expr_vec_to_string(cols),
                where_cond.to_string()
            ),
            Expression::Take {
                cols,
                where_cond: None,
                group_by: Some(group_by),
            } => format!(
                "(take [{}] :group_by {})",
                expr_vec_to_string(cols),
                expr_vec_to_string(group_by)
            ),
            Expression::Take {
                cols,
                where_cond: Some(where_cond),
                group_by: Some(group_by),
            } => format!(
                "(take [{}] :where {} :group_by [{}])",
                expr_vec_to_string(cols),
                where_cond.to_string(),
                expr_vec_to_string(group_by)
            ),
            Expression::Identifier(i) => i.to_string(),
        }
    }
}

#[cfg(test)]
mod lexer_test {
    use super::*;
    use crate::interpreter::lexer::lex;

    #[test]
    fn test_lexer() {
        println!("start");
        let res = lex(
            "take sum(col),col2,col3, 1+1+2 where (col == '78' || col == 52) && col2 > 52 group_by col,col2",
        ).unwrap();

        println!("{:?}", res);

        let mut parser = ExprParser::new(
            "take sum(col),col2,col3, 1+1+2 where (col == '78' || col == 52) && col2 > 52 group_by col,col2",
        ).unwrap();
        let parsed = parser.parse();

        println!("{:?}", parsed);
    }
}
