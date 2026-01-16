pub mod interpreter;
pub mod parser;

use crate::interpreter::interpreter::Interpreter;
use crate::parser::csv::CSVParser;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    #[arg(short, long)]
    filename: String,

    #[arg(short, long)]
    query: String,
}

fn main() {
    let start = std::time::Instant::now();
    let args = Args::parse();
    let csv_parser = CSVParser::new(&args.filename).unwrap();
    let query_result = Interpreter::new(csv_parser)
        .execute_expr(&args.query)
        .unwrap();

    println!("{}", query_result);

    let end = start.elapsed();
    println!("time: {}:{}", end.as_secs(), end.as_millis() % 1000);
}
