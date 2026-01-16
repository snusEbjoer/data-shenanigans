use std::collections::HashMap;

use csv::StringRecord;

use crate::parser::types::Type;

#[derive(Debug, Clone)]
pub struct ColumnMeta {
    pub idx: usize,
    pub data_type: Type,
}

pub type Columns = HashMap<String, ColumnMeta>;

pub struct DataRows<I>
where
    I: Iterator<Item = StringRecord> + Send,
{
    pub columns: Columns,
    pub iter: I,
}

#[derive(Debug)]
pub enum ParsingError {
    CannotParseColumnNames,
    CannotParseData,
    InvalidFileExtension,
    InvalidFilePath,
    InvalidFileData,
    InvalidDataType,
    NoColumnNamed(String),
}

pub trait Parser {
    fn parse(
        &mut self,
    ) -> Result<DataRows<impl Iterator<Item = StringRecord> + Send>, ParsingError>;
}

impl ColumnMeta {
    pub fn new(idx: usize, data_type: Type) -> ColumnMeta {
        ColumnMeta { idx, data_type }
    }
}

impl<I: Iterator<Item = StringRecord> + Send> DataRows<I> {
    pub fn new(columns: Columns, iter: I) -> DataRows<I> {
        DataRows {
            columns: columns,
            iter: iter,
        }
    }

    pub fn get_column(&self, name: &String) -> Option<&ColumnMeta> {
        self.columns.get(name)
    }
}
