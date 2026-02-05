/// Command line arguments for the application.
///
/// # Arguments
///
/// * `sysuser` - If set, indicates to create a system user.
/// * `dir` - If set, indicates a directory containing JSON file(s) to load into the database.
/// * `template` - If set, indicates that the JSON file(s) contain template(s) to load into the database.
/// * `path` - An optional path to a directory or a list of JSON file(s) to load into the database. The value can be a directory or a comma-separated list of files.
extern crate clap;
use clap::{ArgAction, Parser};
use std::path::PathBuf;

///Struct for the Command Line Arguments
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub(crate) struct Args {
    #[arg(
        short = 'u',
        long = "sysuser",
        action = ArgAction::SetTrue,
        help = "Indicates to create a system user."
    )]
    pub sysuser: bool,

    #[arg(
        short = 'd',
        long = "dir",
        action=ArgAction::SetTrue,
        help = "Indicates a directory containing JSON file(s) to import into DB."
    )]
    pub dir: bool,

    #[arg(
        short = 't',
        long = "template",
        action=ArgAction::SetTrue,
        help = "Indicates that JSON file(s) has template(s) to import/export into/from DB."
    )]
    pub template: bool,

    #[arg(
        short = 'i',
        long = "import",
        value_name = "(<directory>) | (<file>[,<file>...])",
        help = "Directory or list of JSON file(s) to import into DB."
    )]
    pub importPath: Option<PathBuf>,

    #[arg(
        short = 'e',
        long = "export",
        value_name = "<directory>",
        help = "Directory for JSON file(s) to export from DB."
    )]
    pub exportPath: Option<PathBuf>,

    #[arg(
        short = 'c',
        long = "connect",
        help = "Test the connectivity of the database."
    )]
    pub dbtest: bool,

    #[arg(
        short = 'g',
        long = "usrgroups",
        help = "Create usergroups from users in database"
    )]
    pub usergroups: bool,
}
