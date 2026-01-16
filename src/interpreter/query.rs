use std::fmt::Display;

pub struct QueryResult {
    headers: Vec<String>,
    data: Vec<Vec<String>>,
}

impl QueryResult {
    pub fn new(headers: Vec<String>, data: Vec<Vec<String>>) -> Self {
        QueryResult { headers, data }
    }
}

impl Display for QueryResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}\n", self.headers.join(", "))?;
        // for row in &self.data {
        //     write!(f, "{}\n", row.join(", "))?;
        // }
        println!("rows: {}", self.data.len());
        Ok(())
    }
}
