use itertools::Itertools;
use std::collections::{HashMap, HashSet, hash_map::Entry};

use crate::interpreter::lexer::Lexem;
use crate::interpreter::parser::Expression;
use crate::parser::parser::{Columns, DataRows};
use crate::parser::types::Type;

#[derive(Debug)]
pub enum ExecutionError {
    NoColumnNamed(String),
    UnexpectedSymbol(Lexem),
    BadFnArg,
    ExpectedSymbol(Lexem),
}

pub fn execute_expr<I: Iterator<Item = Vec<Type>>>(
    data: DataRows<I>,
    expr: Expression,
) -> Result<Vec<Vec<Type>>, ExecutionError> {
    let _identifiers = extract_identifiers(&expr);
    let (cols, where_cond, group_by) = match expr {
        Expression::Take {
            cols,
            where_cond,
            group_by,
        } => (cols, where_cond, group_by),
        _ => return Err(ExecutionError::ExpectedSymbol(Lexem::Take)),
    };

    let res = data
        .iter
        .filter_map(|row| apply_filters(&row, &where_cond, &data.columns));

    if let Some(group_by) = group_by {
        let grouped_data = apply_group_by(res, &data.columns, group_by);
        let query_res = take_grouped(grouped_data, &data.columns, cols.clone())?;
        let col_names: Vec<String> = cols.iter().map(|e| e.to_string()).collect();

        println!("{}", col_names.join(", "));
        for q in query_res {
            println!("{}", q.into_iter().join(", "));
        }
    } else {
        let query_res = take(res, dbg!(cols.clone()), &data.columns)?;
        let col_names: Vec<String> = cols.iter().map(|e| e.to_string()).collect();

        println!("{}", col_names.join(", "));

        for q in query_res.iter().take(10) {
            println!("{}", q.into_iter().join(", "));
        }
    }

    todo!()
}

fn apply_values_for_group(
    columns: &Columns,
    row: &(Vec<Type>, HashMap<String, Vec<Type>>),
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
            match row.0.get(idx) {
                Some(value) => Ok(value.to_expr()),
                None => return Err(ExecutionError::NoColumnNamed(s)),
            }
        }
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

                let mut new_values = match row.1.get(col_name) {
                    Some(v) => v.into_iter().map(|v| v.to_expr()),
                    None => return Err(ExecutionError::NoColumnNamed(col_name.to_string())),
                }
                .collect::<Vec<Expression>>();

                values.append(&mut new_values);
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
            let idx = match dbg!(columns.get(&s)) {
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
                Expression::Binary { .. } | Expression::Unary { .. } | Expression::Number(_),
                Expression::Binary { .. } | Expression::Unary { .. } | Expression::Number(_),
            ) => execute(Expression::Binary {
                left: Box::new(execute(*left.clone())?),
                right: Box::new(execute(*right.clone())?),
                op: operator,
            }),
            (operator, _, _) => {
                println!("{:?}", "HERE");
                Err(ExecutionError::UnexpectedSymbol(operator))
            }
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
                    .iter()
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
    let mut identifiers: HashSet<String> = HashSet::new();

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
            where_cond: _,
            group_by: _,
        } => {
            identifiers.extend(cols.iter().flat_map(|e| extract_identifiers(e)));
        }
        Expression::Identifier(i) => {
            identifiers.insert(i.to_string());
        }
    }

    return identifiers.iter().map(|v| v.to_string()).collect();
}

fn apply_filters(
    row: &Vec<Type>,
    where_cond: &Option<Box<Expression>>,
    columns: &Columns,
) -> Option<Vec<Type>> {
    if let Some(where_cond) = where_cond {
        if let Ok(expr) = apply_values(columns, row, *where_cond.clone()) {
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

    Some(row.clone())
}

fn apply_group_by<I: Iterator<Item = Vec<Type>>>(
    data: I,
    columns: &Columns,
    group_by: Vec<Expression>,
) -> HashMap<String, (Vec<Type>, HashMap<String, Vec<Type>>)> {
    let mut res: HashMap<String, (Vec<Type>, HashMap<String, Vec<Type>>)> = HashMap::new();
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

    for row in data {
        let mut key: String = String::new();
        let mut in_group_by: Vec<Type> = Vec::new();
        let mut rest: HashMap<String, Vec<Type>> = HashMap::new();

        for (i, v) in row.into_iter().enumerate() {
            if col_indexes.iter().any(|idx| *idx == i) {
                key += &v.to_string();
                in_group_by.push(v);
            } else {
                let col_name = idx_to_name.get(&i).unwrap();
                rest.entry(col_name.clone()).or_insert(Vec::new()).push(v);
            }
        }

        match res.entry(key.clone()) {
            Entry::Occupied(mut entry) => {
                let (_, xs) = entry.get_mut();
                for (k, mut v) in rest.drain() {
                    xs.entry(k).or_insert(Vec::new()).append(&mut v);
                }
            }
            Entry::Vacant(_) => {
                res.insert(key, (in_group_by, rest));
            }
        }
    }

    res
}

fn take_grouped(
    data: HashMap<String, (Vec<Type>, HashMap<String, Vec<Type>>)>,
    columns: &Columns,
    cols: Vec<Expression>,
) -> Result<Vec<Vec<String>>, ExecutionError> {
    let mut exprs: Vec<Vec<Expression>> = Vec::new();

    for (_, row) in data {
        exprs.push(
            cols.iter()
                .flat_map(|e| apply_values_for_group(columns, &row, e.clone()))
                .collect(),
        );
    }

    Ok(exprs
        .into_iter()
        .map(|e| e.into_iter().map(|e| execute(e).unwrap()))
        .map(|e| e.into_iter().map(|e| e.to_string()).collect())
        .collect())
}

fn take<I: Iterator<Item = Vec<Type>>>(
    data: I,
    cols: Vec<Expression>,
    columns: &Columns,
) -> Result<Vec<Vec<String>>, ExecutionError> {
    let mut exprs: Vec<Vec<Expression>> = Vec::new();

    for row in data {
        exprs.push(
            cols.iter()
                .map(|e| apply_values(columns, &row, e.clone()).unwrap())
                .collect(),
        );
    }

    Ok(exprs
        .into_iter()
        .map(|e| e.into_iter().map(|e| execute(e).unwrap()))
        .map(|e| e.into_iter().map(|e| e.to_string()).collect())
        .collect())
}
