//! Command-line argument definitions for the backend service.

use clap::{ ArgAction, Parser };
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

    #[arg(
        short = 's',
        long = "swagger",
        action = ArgAction::SetTrue,
        help = "Enable Swagger UI for API documentation. This option is only effective when starting the API server."
    )]
    pub(crate) swagger: bool,

    #[arg(
        long = "plugins-catalog",
        action = ArgAction::SetTrue,
        help = "Get all plugins catalog information and print it to stdout in JSON format."
    )]
    pub(crate) plugins_catalog: bool,

    #[arg(
        long = "secret-key-file",
        value_name = "<file>",
        conflicts_with = "secret_key_stdin",
        help = "Read the CLI credential from a protected file. The content must equal Rocket's effective secret_key."
    )]
    pub(crate) secret_key_file: Option<PathBuf>,

    #[arg(
        long = "secret-key-stdin",
        action = ArgAction::SetTrue,
        conflicts_with = "secret_key_file",
        help = "Read the CLI credential from piped standard input. Interactive echoing terminals are rejected."
    )]
    pub(crate) secret_key_stdin: bool,
}

impl Args {
    pub(crate) fn has_operational_command(&self) -> bool {
        self.dbtest ||
            self.sysuser ||
            self.import_path.is_some() ||
            self.export_path.is_some() ||
            self.plugins_catalog
    }

    pub(crate) fn should_start_api(&self) -> bool {
        !self.has_operational_command()
    }

    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        if self.dir && self.import_path.is_none() {
            return Err("--dir requires --import <directory>");
        }

        if self.template && self.import_path.is_none() && self.export_path.is_none() {
            return Err("--template requires --import or --export");
        }

        if
            (self.secret_key_file.is_some() || self.secret_key_stdin) &&
            !self.has_operational_command()
        {
            return Err(
                "CLI secret input is only valid with --sysuser, --import, --export, or --connect"
            );
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_start_does_not_require_cli_authorization() {
        let args = Args::try_parse_from(["BackendSrv"]).expect("arguments should parse");
        assert!(args.should_start_api());
        assert!(!args.has_operational_command());
        assert!(args.validate().is_ok());
    }

    #[test]
    fn every_operational_command_requires_cli_authorization() {
        for command in ["--sysuser", "--connect", "--import", "--export"] {
            let values = match command {
                "--import" => vec!["BackendSrv", command, "input.json"],
                "--export" => vec!["BackendSrv", command, "output"],
                _ => vec!["BackendSrv", command],
            };

            let args = Args::try_parse_from(values).expect("arguments should parse");
            assert!(args.has_operational_command(), "{command} must be protected");
            assert!(!args.should_start_api());
            assert!(args.validate().is_ok());
        }
    }

    #[test]
    fn rejects_orphaned_modifiers_and_secret_sources() {
        let directory = Args::try_parse_from(["BackendSrv", "--dir"]).unwrap();
        assert!(directory.validate().is_err());

        let template = Args::try_parse_from(["BackendSrv", "--template"]).unwrap();
        assert!(template.validate().is_err());

        let secret = Args::try_parse_from([
            "BackendSrv",
            "--secret-key-file",
            "/run/secrets/ezf-cli",
        ]).unwrap();
        assert!(secret.validate().is_err());
    }
}
