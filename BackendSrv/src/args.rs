//! Command-line argument definitions for the backend service.

use clap::{ArgAction, Parser};
use std::path::PathBuf;

/// Command-line arguments for operational tasks and API startup.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub(crate) struct Args {
    #[arg(
        short = 'u',
        long = "sysuser",
        action = ArgAction::SetTrue,
        help = "Create or update the configured system user."
    )]
    pub(crate) sysuser: bool,

    #[arg(
        short = 'd',
        long = "dir",
        action = ArgAction::SetTrue,
        help = "Treat --import as a directory and import all JSON files from it."
    )]
    pub(crate) dir: bool,

    #[arg(
        short = 't',
        long = "template",
        action = ArgAction::SetTrue,
        help = "Import/export process templates instead of process data."
    )]
    pub(crate) template: bool,

    #[arg(
        short = 'i',
        long = "import",
        value_name = "(<directory>) | (<file>[,<file>...])",
        help = "Directory or comma-separated JSON file list to import into the database."
    )]
    pub(crate) import_path: Option<PathBuf>,

    #[arg(
        short = 'e',
        long = "export",
        value_name = "<directory>",
        help = "Directory for JSON files exported from the database."
    )]
    pub(crate) export_path: Option<PathBuf>,

    #[arg(
        short = 'c',
        long = "connect",
        action = ArgAction::SetTrue,
        help = "Test database connectivity."
    )]
    pub(crate) dbtest: bool,
}

impl Args {
    pub(crate) fn should_start_api(&self) -> bool {
        !self.dbtest
            && !self.sysuser
            && !self.dir
            && !self.template
            && self.import_path.is_none()
            && self.export_path.is_none()
    }
}
