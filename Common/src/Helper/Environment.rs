#![allow(non_snake_case)]

use std::collections::HashMap;

/// A small key-value parser for command-line style arguments.
///
/// Values are expected as `key=value`. Defaults can be supplied as semicolon-separated
/// `key=value` pairs. Malformed entries are ignored instead of panicking.
#[derive(Default)]
pub struct CommandLine {
    args: HashMap<String, String>,
}

impl CommandLine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ArgAsString(&self, key: String) -> String {
        self.args.get(&key).cloned().unwrap_or_default()
    }

    pub fn ArgAsLong(&self, key: String) -> i64 {
        self.args
            .get(&key)
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(-1)
    }

    pub fn ArgAsDouble(&self, key: String) -> f64 {
        self.args
            .get(&key)
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(-1.0)
    }

    pub fn ParseArgs(&mut self, arguments: Vec<String>, default: String) {
        self.ParseDefaults(default);

        for argument in arguments {
            self.insert_key_value(&argument);
        }
    }

    fn ParseDefaults(&mut self, default: String) {
        if default.is_empty() {
            return;
        }

        for argument in default.split(';') {
            self.insert_key_value(argument);
        }
    }

    fn insert_key_value(&mut self, argument: &str) {
        let Some((key, value)) = argument.split_once('=') else {
            return;
        };

        let key = key.trim();
        if key.is_empty() {
            return;
        }

        self.args.insert(key.to_string(), value.to_string());
    }
}
