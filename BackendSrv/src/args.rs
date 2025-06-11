/// Command line arguments for the application.
///
/// # Arguments
///
/// * `loaderfile` - Optional path to a JSON file to load, specified with `-l` or `--load`.
///   The value should be a path to a file with a `.json` extension.
extern crate clap;
use clap::{ArgAction, Parser};
use std::path::PathBuf;

///Struct for the Command Line Arguments
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Args {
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
        help = "Indicates a directory containing JSON file(s) to load into DB."
    )]
    pub dir: bool,

    #[arg(
        short = 't',
        long = "template",
        action=ArgAction::SetTrue,
        help = "Indicates that JSON file(s) has template(s) to load into DB."
    )]
    pub template: bool,

    #[arg(
        short = 'l',
        long = "load",
        value_name = "(<directory>) | (<file>[,<file>...])",
        help = "Directory or list of JSON file(s) to load into DB."
    )]
    pub path: Option<PathBuf>,
}
