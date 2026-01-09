use crate::parser::parser::{ColumnMeta, Columns, DataRows, Parser, ParsingError};
use crate::parser::types::Type;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};

const CSV_SEPARATOR: char = ',';

pub struct CSVParser {
    reader: BufReader<File>,
}

pub struct CSVData<'a> {
    curr_line: String,
    reader: &'a mut BufReader<File>,
}

impl CSVParser {
    pub fn new(file_path: String) -> Result<CSVParser, ParsingError> {
        if !file_path.ends_with(".csv") {
            return Err(ParsingError::InvalidFileExtension);
        }

        let file = match std::fs::File::open(file_path) {
            Ok(f) => f,
            Err(_) => return Err(ParsingError::InvalidFilePath),
        };

        let reader = BufReader::new(file);

        Ok(CSVParser { reader })
    }

    fn get_columns(&mut self) -> Result<Columns, ParsingError> {
        let mut columns_buf = String::new();
        self.reader
            .read_line(&mut columns_buf)
            .map_err(|_| ParsingError::CannotParseColumnNames)?;

        let columns = columns_buf
            .split(CSV_SEPARATOR)
            .map(|s| s.trim().to_string());

        let mut meta_buf = String::new();
        let read = self
            .reader
            .read_line(&mut meta_buf)
            .map_err(|_| ParsingError::CannotParseColumnNames)?;

        self.reader
            .seek_relative(-(read as i64))
            .map_err(|_| ParsingError::CannotParseColumnNames)?;

        let meta = meta_buf
            .split(CSV_SEPARATOR)
            .enumerate()
            .map(|(i, s)| ColumnMeta::new(i, Type::new(s.trim())));

        Ok(HashMap::from_iter(
            columns.zip(meta).map(|(k, v)| (k.clone(), v.clone())),
        ))
    }
}

impl Parser for CSVParser {
    fn parse(&mut self) -> Result<DataRows<impl Iterator<Item = Vec<Type>>>, ParsingError> {
        let columns = dbg!(self.get_columns()?);
        Ok(DataRows::new(columns, CSVData::new(&mut self.reader)))
    }
}

impl<'a> CSVData<'a> {
    pub fn new(reader: &'a mut BufReader<File>) -> CSVData<'a> {
        CSVData {
            curr_line: String::new(),
            reader,
        }
    }
}

impl<'a> Iterator for CSVData<'a> {
    type Item = Vec<Type>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.reader.read_line(&mut self.curr_line) {
            Ok(0) => None,
            Ok(_) => {
                let row = self
                    .curr_line
                    .split(CSV_SEPARATOR)
                    .map(|s| Type::new(s.trim()))
                    .collect();
                self.curr_line.clear();

                Some(row)
            }
            Err(_) => return None,
        }
    }
}
