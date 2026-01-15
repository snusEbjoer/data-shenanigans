use crate::parser::parser::{ColumnMeta, Columns, DataRows, Parser, ParsingError};
use crate::parser::types::Type;
use csv::{Reader, StringRecordsIter};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};

const CSV_SEPARATOR: char = ',';

pub struct CSVParser {
    reader: Reader<BufReader<File>>,
    buf_reader: BufReader<File>,
}

pub struct CSVData<'a> {
    reader: StringRecordsIter<'a, BufReader<File>>,
}

impl CSVParser {
    pub fn new(file_path: &str) -> Result<CSVParser, ParsingError> {
        if !file_path.ends_with(".csv") {
            return Err(ParsingError::InvalidFileExtension);
        }

        let file = match std::fs::File::open(file_path) {
            Ok(f) => f,
            Err(_) => return Err(ParsingError::InvalidFilePath),
        };

        let file2 = match std::fs::File::open(file_path) {
            Ok(f) => f,
            Err(_) => return Err(ParsingError::InvalidFilePath),
        };

        let reader = Reader::from_reader(BufReader::new(file));

        Ok(CSVParser {
            reader,
            buf_reader: BufReader::new(file2),
        })
    }

    fn get_columns(&mut self) -> Result<Columns, ParsingError> {
        let mut columns_buf = String::new();

        self.buf_reader
            .read_line(&mut columns_buf)
            .map_err(|_| ParsingError::CannotParseColumnNames)?;

        let columns = columns_buf
            .split(CSV_SEPARATOR)
            .map(|s| s.trim().to_string());

        let mut meta_buf = String::new();
        let read = self
            .buf_reader
            .read_line(&mut meta_buf)
            .map_err(|_| ParsingError::CannotParseColumnNames)?;

        self.buf_reader
            .seek_relative(-(read as i64))
            .map_err(|_| ParsingError::CannotParseColumnNames)?;

        let meta: Vec<ColumnMeta> = split_line(&meta_buf, CSV_SEPARATOR)
            .iter()
            .enumerate()
            .map(|(i, s)| ColumnMeta::new(i, Type::new(s.trim())))
            .collect();

        Ok(HashMap::from_iter(
            columns.zip(meta).map(|(k, v)| (k.clone(), v.clone())),
        ))
    }
}

impl Parser for CSVParser {
    fn parse(&mut self) -> Result<DataRows<impl Iterator<Item = Vec<Type>>>, ParsingError> {
        let columns = self.get_columns()?;
        Ok(DataRows::new(columns, CSVData::new(self.reader.records())))
    }
}

impl<'a> CSVData<'a> {
    pub fn new(reader: StringRecordsIter<'a, BufReader<File>>) -> CSVData<'a> {
        CSVData { reader }
    }
}

impl<'a> Iterator for CSVData<'a> {
    type Item = Vec<Type>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(row) = self.reader.next() {
            return match row {
                Ok(r) => Some(r.into_iter().map(|s| Type::new(s)).collect::<Vec<Type>>()),
                Err(_) => None,
            };
        }

        None
    }
}

fn split_line(line: &String, sep: char) -> Vec<String> {
    let mut res = Vec::new();
    let mut ignore_sep = false;

    let chunk = &mut String::new();
    for c in line.chars() {
        match c {
            '"' => {
                ignore_sep = !ignore_sep;
            }
            c if c == sep && !ignore_sep => {
                res.push(chunk.clone());
                chunk.clear();
                continue;
            }
            c => {
                chunk.push(c);
            }
        };
    }

    res.push(chunk.clone());
    res
}
