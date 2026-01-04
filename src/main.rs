pub mod interpreter;
use crate::interpreter::lexer::lex;

fn main() {
    println!("Hello, world!");

    let _ = lex("1 + 2");
}
