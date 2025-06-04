/// External crate import for the `clap` library, which is used for parsing command-line arguments.
///
/// `clap` provides a simple way to define and parse CLI arguments, subcommands, and options.
/// For more information, see: https://docs.rs/clap
extern crate clap;
use clap::Parser;
use std::path::PathBuf;

///Struct for the Command Line Arguments
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Args {
    #[arg(short = 'u', long = "user", value_name = "username=firstname_lastname")]
    pub username: Option<String>,
    #[arg(
        short = 'l',
        long = "load",
        value_name = "<path_to_file/><filename>.json"
    )]
    pub loaderfile: Option<PathBuf>,
}
