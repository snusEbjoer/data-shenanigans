use std::collections::{HashMap, hash_map::Entry};

use crate::interpreter::lexer::Lexem;
use crate::interpreter::parser::{ExprParser, Expression};
use crate::interpreter::query::QueryResult;
use crate::parser::parser::{Columns, Parser};
use crate::parser::types::Type;

use csv::{ByteRecord, StringRecord};
use itertools::Itertools;
use rayon::prelude::*;

#[derive(Debug)]
pub enum ExecutionError {
    NoColumnNamed(String),
    UnexpectedSymbol(Lexem),
    BadFnArg,
    ExpectedSymbol(Lexem),
}

pub struct Interpreter<P: Parser> {
    parser: P,
}

fn measure_time<T>(f: impl FnOnce() -> T, name: &str) -> T {
    let start = std::time::Instant::now();
    let res = f();
    let end = start.elapsed().as_millis();
    println!("Execution time of {}: {}:{}", name, end / 1000, end % 1000);
    res
}

impl<P: Parser> Interpreter<P> {
    pub fn new(parser: P) -> Self {
        Interpreter { parser }
    }

    pub fn execute_expr(&mut self, query: &str) -> Result<QueryResult, ExecutionError> {
        let expr = ExprParser::new(query)
            .map_err(|_| ExecutionError::UnexpectedSymbol(Lexem::EOF))?
            .parse()
            .map_err(|_| ExecutionError::UnexpectedSymbol(Lexem::EOF))?;

        let identifiers = extract_identifiers(&expr);

        let (cols, where_cond, group_by) = match expr {
            Expression::Take {
                cols,
                where_cond,
                group_by,
            } => (cols, where_cond, group_by),
            _ => return Err(ExecutionError::ExpectedSymbol(Lexem::Take)),
        };

        let data = self
            .parser
            .parse()
            .map_err(|_| ExecutionError::UnexpectedSymbol(Lexem::EOF))?;

        let used_idxses = identifiers
            .iter()
            .filter_map(|i| match data.columns.get(i) {
                Some(meta) => Some(meta.idx),
                None => None,
            })
            .sorted()
            .collect::<Vec<usize>>();

        let res = data
            .iter
            .par_bridge()
            .filter_map(|row| apply_filters(row, &where_cond, &data.columns, &used_idxses));

        let used_columns: Columns = used_idxses
            .iter()
            .enumerate()
            .filter_map(|(new_idx, i)| {
                let (key, value) = match data.columns.iter().find(|(_, v)| v.idx == *i) {
                    Some(v) => v,
                    None => return None,
                };
                let mut new_val = value.clone();
                new_val.idx = new_idx;

                Some((key.clone(), new_val))
            })
            .collect();

        let col_names: Vec<String> = cols.iter().map(|e| e.to_string()).collect();

        if let Some(group_by) = group_by {
            let grouped_data =
                measure_time(|| apply_group_by(res, &used_columns, group_by), "group_by");
            let query_res = measure_time(
                || take_grouped(grouped_data, &used_columns, cols.clone()),
                "take_grouped",
            )?;

            Ok(QueryResult::new(col_names, query_res))
        } else {
            let query_res = measure_time(|| take(res, cols.clone(), &used_columns), "take")?;
            Ok(QueryResult::new(col_names, query_res))
        }
    }
}

fn apply_values_for_group(
    columns: &Columns,
    row: &(HashMap<String, Type>, HashMap<String, Vec<Type>>),
    expr: Expression,
) -> Result<Expression, ExecutionError> {
    match expr {
        Expression::Number(n) => Ok(Expression::Number(n)),
        Expression::String(s) => Ok(Expression::String(s)),
        Expression::Boolean(b) => Ok(Expression::Boolean(b)),
        Expression::Identifier(s) => match row.0.get(&s) {
            Some(value) => Ok(value.to_expr()),
            None => return Err(ExecutionError::NoColumnNamed(s)),
        },
        Expression::Binary { left, right, op } => Ok(Expression::Binary {
            left: Box::new(apply_values_for_group(columns, row, *left)?),
            right: Box::new(apply_values_for_group(columns, row, *right)?),
            op,
        }),
        Expression::Unary { right, op } => Ok(Expression::Unary {
            right: Box::new(apply_values_for_group(columns, row, *right)?),
            op,
        }),
        Expression::Take { .. } => todo!(),
        Expression::Fn {
            name,
            args,
            mut values,
        } => match name.as_str() {
            "sum" => {
                let col_name = match args.get(0) {
                    Some(Expression::Identifier(s)) => s,
                    _ => return Err(ExecutionError::BadFnArg),
                };

                match row.1.get(col_name) {
                    Some(v) => v.into_iter().for_each(|v| values.push(v.to_expr())),
                    None => return Err(ExecutionError::NoColumnNamed(col_name.to_string())),
                };

                Ok(Expression::Fn { name, args, values })
            }
            _ => todo!(),
        },
    }
}

fn apply_values(
    columns: &Columns,
    row: &Vec<Type>,
    expr: Expression,
) -> Result<Expression, ExecutionError> {
    match expr {
        Expression::Number(n) => Ok(Expression::Number(n)),
        Expression::String(s) => Ok(Expression::String(s)),
        Expression::Boolean(b) => Ok(Expression::Boolean(b)),
        Expression::Identifier(s) => {
            let idx = match columns.get(&s) {
                Some(meta) => meta.idx,
                None => return Err(ExecutionError::NoColumnNamed(s)),
            };
            match row.get(idx) {
                Some(value) => Ok(value.to_expr()),
                None => return Err(ExecutionError::NoColumnNamed(s)),
            }
        }
        Expression::Binary { left, right, op } => Ok(Expression::Binary {
            left: Box::new(apply_values(columns, row, *left)?),
            right: Box::new(apply_values(columns, row, *right)?),
            op,
        }),
        Expression::Unary { right, op } => Ok(Expression::Unary {
            right: Box::new(apply_values(columns, row, *right)?),
            op,
        }),
        Expression::Take { .. } => todo!(),
        Expression::Fn {
            name,
            args,
            mut values,
        } => match name.as_str() {
            "sum" => {
                let col_name = match args.get(0) {
                    Some(Expression::Identifier(s)) => s,
                    _ => return Err(ExecutionError::BadFnArg),
                };

                let col_meta = match columns.get(col_name) {
                    Some(v) => v,
                    None => return Err(ExecutionError::NoColumnNamed(col_name.to_string())),
                };

                match row.get(col_meta.idx) {
                    Some(v) => values.push(v.to_expr()),
                    None => return Err(ExecutionError::NoColumnNamed(col_name.to_string())),
                };

                Ok(Expression::Fn { name, args, values })
            }
            _ => todo!(),
        },
    }
}

fn execute(expr: Expression) -> Result<Expression, ExecutionError> {
    match expr {
        Expression::Number(n) => Ok(Expression::Number(n)),
        Expression::String(s) => Ok(Expression::String(s)),
        Expression::Boolean(b) => Ok(Expression::Boolean(b)),
        Expression::Identifier(s) => Ok(Expression::Identifier(s)),
        Expression::Binary { left, right, op } => match (op, *left.clone(), *right.clone()) {
            (Lexem::SLASH, Expression::Number(x), Expression::Number(y)) => {
                Ok(Expression::Number(x / y))
            }
            (Lexem::STAR, Expression::Number(x), Expression::Number(y)) => {
                Ok(Expression::Number(x * y))
            }
            (Lexem::MINUS, Expression::Number(x), Expression::Number(y)) => {
                Ok(Expression::Number(x - y))
            }
            (Lexem::PLUS, Expression::Number(x), Expression::Number(y)) => {
                Ok(Expression::Number(x + y))
            }
            (Lexem::GT, Expression::Number(x), Expression::Number(y)) => {
                Ok(Expression::Boolean(x > y))
            }
            (Lexem::GTE, Expression::Number(x), Expression::Number(y)) => {
                Ok(Expression::Boolean(x >= y))
            }
            (Lexem::LT, Expression::Number(x), Expression::Number(y)) => {
                Ok(Expression::Boolean(x < y))
            }
            (Lexem::LTE, Expression::Number(x), Expression::Number(y)) => {
                Ok(Expression::Boolean(x <= y))
            }
            (Lexem::EQ, Expression::Number(x), Expression::Number(y)) => {
                Ok(Expression::Boolean(x == y))
            }
            (Lexem::EQ, Expression::String(x), Expression::String(y)) => {
                Ok(Expression::Boolean(x == y))
            }
            (Lexem::EQ, Expression::Boolean(x), Expression::Boolean(y)) => {
                Ok(Expression::Boolean(x == y))
            }
            (Lexem::NEQ, Expression::Number(x), Expression::Number(y)) => {
                Ok(Expression::Boolean(x != y))
            }
            (Lexem::NEQ, Expression::String(x), Expression::String(y)) => {
                Ok(Expression::Boolean(x != y))
            }
            (Lexem::NEQ, Expression::Boolean(x), Expression::Boolean(y)) => {
                Ok(Expression::Boolean(x != y))
            }
            (Lexem::AND, Expression::Boolean(x), Expression::Boolean(y)) => {
                Ok(Expression::Boolean(x && y))
            }
            (Lexem::OR, Expression::Boolean(x), Expression::Boolean(y)) => {
                Ok(Expression::Boolean(x || y))
            }
            (
                operator,
                Expression::Binary { .. }
                | Expression::Unary { .. }
                | Expression::Fn { .. }
                | Expression::Number(_),
                Expression::Binary { .. }
                | Expression::Unary { .. }
                | Expression::Fn { .. }
                | Expression::Number(_),
            ) => execute(Expression::Binary {
                left: Box::new(execute(*left.clone())?),
                right: Box::new(execute(*right.clone())?),
                op: operator,
            }),
            (operator, _, _) => Err(ExecutionError::UnexpectedSymbol(operator)),
        },
        Expression::Unary { op, right } => match (op.clone(), *right) {
            (Lexem::BANG, Expression::Boolean(x)) => Ok(Expression::Boolean(!x)),
            (Lexem::MINUS, Expression::Number(x)) => Ok(Expression::Number(-x)),
            _ => Err(ExecutionError::UnexpectedSymbol(op)),
        },
        Expression::Take { .. } => todo!(),
        Expression::Fn {
            name,
            args: _,
            values,
        } => match name.as_str() {
            "sum" => Ok(Expression::Number(
                values
                    .into_par_iter()
                    .map(|v| match v {
                        Expression::Number(n) => n,
                        _ => todo!(),
                    })
                    .sum(),
            )),
            _ => todo!(),
        },
    }
}

fn extract_identifiers(expr: &Expression) -> Vec<String> {
    let mut identifiers: Vec<String> = Vec::new();

    match expr {
        Expression::Number(_) | Expression::String(_) | Expression::Boolean(_) => (),
        Expression::Fn {
            name: _,
            args,
            values: _,
        } => {
            identifiers.extend(&mut args.iter().flat_map(|e| extract_identifiers(e)));
        }
        Expression::Binary { left, right, op: _ } => {
            identifiers.extend(extract_identifiers(left));
            identifiers.extend(extract_identifiers(right));
        }
        Expression::Unary { op: _, right } => {
            identifiers.extend(extract_identifiers(right));
        }
        Expression::Take {
            cols,
            where_cond,
            group_by,
        } => {
            identifiers.extend(cols.iter().flat_map(|e| extract_identifiers(e)));
            identifiers.extend(
                group_by
                    .iter()
                    .flat_map(|e| e.iter().flat_map(|e| extract_identifiers(e))),
            );
            if let Some(where_cond) = where_cond {
                identifiers.extend(extract_identifiers(where_cond));
            }
        }
        Expression::Identifier(i) => {
            identifiers.push(i.to_string());
        }
    }

    return identifiers.iter().map(|v| v.to_string()).unique().collect();
}

fn apply_filters(
    row: ByteRecord,
    where_cond: &Option<Box<Expression>>,
    columns: &Columns,
    used_idxses: &Vec<usize>,
) -> Option<Vec<Type>> {
    let type_row = StringRecord::from_byte_record_lossy(row)
        .into_iter()
        .enumerate()
        .filter_map(|(i, v)| match used_idxses.contains(&i) {
            true => Some(Type::new(v)),
            false => None,
        })
        .collect();

    if let Some(where_cond) = where_cond {
        if let Ok(expr) = apply_values(columns, &type_row, *where_cond.clone()) {
            if let Ok(expr) = execute(expr) {
                match expr {
                    Expression::Boolean(b) => {
                        if !b {
                            return None;
                        }
                    }
                    _ => return None,
                }
            }
        }
    };

    Some(type_row)
}

fn apply_group_by<I: ParallelIterator<Item = Vec<Type>> + Send>(
    data: I,
    columns: &Columns,
    group_by: Vec<Expression>,
) -> HashMap<String, (HashMap<String, Type>, HashMap<String, Vec<Type>>)> {
    let res: HashMap<String, (HashMap<String, Type>, HashMap<String, Vec<Type>>)> = HashMap::new();
    let col_names: Vec<String> = group_by
        .iter()
        .map(|e| match e {
            Expression::Identifier(i) => i.clone(),
            _ => todo!(),
        })
        .collect();

    let col_indexes: Vec<usize> = col_names
        .iter()
        .map(|n| match columns.get(n) {
            Some(i) => i.idx,
            None => todo!(),
        })
        .collect();

    let idx_to_name: HashMap<usize, String> =
        columns.iter().map(|(k, v)| (v.idx, k.clone())).collect();

    data.fold(
        || res.clone(),
        |mut acc, row| {
            let mut key: String = String::new();
            let mut in_group_by: HashMap<String, Type> = HashMap::new();
            let mut rest: HashMap<String, Vec<Type>> = HashMap::new();

            for (i, v) in row.into_iter().enumerate() {
                let col_name = idx_to_name.get(&i).unwrap().to_string();
                if col_indexes.iter().any(|idx| *idx == i) {
                    key += &v.to_string();
                    in_group_by.insert(col_name, v);
                } else {
                    rest.entry(col_name).or_insert(Vec::new()).push(v);
                }
            }

            match acc.entry(key.clone()) {
                Entry::Occupied(mut entry) => {
                    let (_, xs) = entry.get_mut();
                    for (k, mut v) in rest.drain() {
                        xs.entry(k).or_insert(Vec::new()).append(&mut v);
                    }
                }
                Entry::Vacant(_) => {
                    acc.insert(key, (in_group_by, rest));
                }
            }

            acc
        },
    )
    .reduce(
        || HashMap::new(),
        |m1, mut m2| {
            m2.drain()
                .fold(m1, |mut acc, (k, (in_group_by, mut rest))| {
                    match acc.entry(k.clone()) {
                        Entry::Occupied(mut entry) => {
                            let (_, xs) = entry.get_mut();
                            for (k, mut v) in rest.drain() {
                                xs.entry(k).or_insert(Vec::new()).append(&mut v);
                            }
                        }
                        Entry::Vacant(_) => {
                            acc.insert(k, (in_group_by, rest));
                        }
                    }

                    acc
                })
        },
    )
}

fn take_grouped(
    data: HashMap<String, (HashMap<String, Type>, HashMap<String, Vec<Type>>)>,
    columns: &Columns,
    cols: Vec<Expression>,
) -> Result<Vec<Vec<String>>, ExecutionError> {
    let exprs: Vec<Vec<String>> = data
        .into_par_iter()
        .map(|(_, row)| {
            cols.clone()
                .into_iter()
                .map(|e| apply_values_for_group(columns, &row, e).unwrap())
                .collect::<Vec<Expression>>()
        })
        .map(|e| {
            e.into_iter()
                .map(|e| execute(e).unwrap().to_string())
                .collect()
        })
        .collect();

    Ok(exprs)
}

fn take<I: ParallelIterator<Item = Vec<Type>> + Send>(
    data: I,
    cols: Vec<Expression>,
    columns: &Columns,
) -> Result<Vec<Vec<String>>, ExecutionError> {
    if cols.iter().all(|e| match e {
        Expression::Fn { .. } => true,
        _ => false,
    }) {
        let res_cols = data
            .fold(
                || cols.clone(),
                |acc, row| {
                    acc.into_iter()
                        .map(|e| apply_values(columns, &row, e).unwrap())
                        .collect()
                },
            )
            .map(|e| {
                e.into_iter()
                    .map(|e| execute(e).unwrap().to_string())
                    .collect()
            })
            .collect::<Vec<String>>();

        return Ok(vec![res_cols]);
    }

    let exprs = data.map(|row| {
        cols.iter()
            .map(|e| {
                execute(apply_values(columns, &row, e.clone()).unwrap())
                    .unwrap()
                    .to_string()
            })
            .collect::<Vec<String>>()
    });

    Ok(exprs.collect())
}
