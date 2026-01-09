pub mod interpreter;
pub mod parser;

use crate::interpreter::interpreter::execute_expr;
use crate::interpreter::lexer::lex;
use crate::interpreter::parser::Parser;
use crate::parser::csv::CSVParser;
use crate::parser::parser::Parser as Parser2;

fn main() {
    let lexems = dbg!(lex("take Name, City"));
    let expr = dbg!(Parser::new(lexems.unwrap()).parse().unwrap());
    let mut parser = CSVParser::new("./../example.csv".to_string()).unwrap();
    let parsed = parser.parse().unwrap();
    execute_expr(parsed, expr).unwrap();
}
