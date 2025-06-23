use odbc::{safe::AutocommitMode, Cursor};
use std::error::Error;

pub mod Engine;

pub(crate) trait Extract {
    fn extract<T>(&mut self, cols: i16) -> anyhow::Result<T, Box<dyn Error>>
    where
        T: OdbcSupportedType;
}

impl<'s, 'a: 's, S: 's, AC: AutocommitMode> Extract for Cursor<'s, 'a, 'a, S, AC> {
    fn extract<T>(&mut self, cols: i16) -> anyhow::Result<T, Box<dyn Error>>
    where
        T: OdbcSupportedType,
    {
        OdbcSupportedType::extract_from_row(self, cols)
    }
}

pub trait OdbcSupportedType
where
    Self: Sized,
{
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>>;
}
