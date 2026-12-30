#[derive(Debug)]
pub enum ProductivityError {
    Invalid(&'static str),
    Missing(&'static str),
    Database(rusqlite::Error),
    Export(std::io::Error),
}

impl From<rusqlite::Error> for ProductivityError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}
