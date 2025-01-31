use std::io::{Error, ErrorKind};

use UseCases::{
    Interfaces::{IDataSource::IDataSource, IResponse::IResponse},
    Operation::Action,
};

use crate::{DataTypes::DatabaseResponse::DatabaseResponse, Interfaces::IDetail::IDetail};

/*
 * This file represents the database module
 * This module is used to define the database domain
 */
#[derive(Default)]
pub(crate) struct Database {
    pub(crate) options: Option<Box<dyn IDetail>>,
}

impl IDataSource for Database {
    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        let response = DatabaseResponse::default();

        let action = self.getAction();
        match action {
            Action::Load => {
                println!("Ok - now data imported from database!")
            }
            Action::Save => {
                println!("Ok - now data exported to database!")
            }
            Action::Delete => {
                println!("Ok - now data deleted from database!")
            }
            Action::Filter => {
                println!("Ok - now database data filtered!")
            }
            Action::Unknown => {
                return Err(Error::from(ErrorKind::Unsupported).into());
            }
        }

        Ok(Box::new(response))
    }

    /*
     * This function returns the action of the plugin
     */
    fn getAction(&self) -> Action {
        if self.options.is_some() {
            return self.options.as_ref().unwrap().action();
        }

        Action::Unknown
    }
}

/*
 * This implementation is used to implement the Load struct
 */
impl Database {
    /*
     * This function is used to setup the domain
     */
    pub(crate) fn new(option: Box<dyn IDetail>) -> Self {
        let mut this = Self::default();
        this.options = Some(option);
        this
    }
}
