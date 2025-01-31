use std::io::{Error, ErrorKind};

use UseCases::{
    Interfaces::{IDataSource::IDataSource, IResponse::IResponse},
    Operation::Action,
};

use crate::{DataTypes::FileResponse::FileResponse, Interfaces::IDetail::IDetail};

/*
 * This file represents the database module
 * This module is used to define the database domain
 */
#[derive(Default)]
pub(crate) struct File {
    pub(crate) options: Option<Box<dyn IDetail>>,
}

impl IDataSource for File {
    /*
     * This function is used to apply the domain
     */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        let response = FileResponse::default();

        let action = self.getAction();
        match action {
            Action::Load => {
                println!("Ok - now data imported from file!")
            }
            Action::Save => {
                println!("Ok - now data exported to file!")
            }
            Action::Delete => {
                println!("Ok - now data deleted from file!")
            }
            Action::Filter => {
                println!("Ok - now file data filtered!")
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
impl File {
    /*
     * This function is used to setup the domain
     */
    pub(crate) fn new(option: Box<dyn IDetail>) -> Self {
        let mut this = Self::default();
        this.options = Some(option);
        this
    }
}
