#![allow(non_snake_case)]

use std::collections::HashMap;

pub struct CommandLine {
    args: HashMap<String, String>,
}

impl CommandLine {
    pub fn new() -> Self {
        Self {
            args: HashMap::new(),
        }
    }

    /// <summary>
    /// Arguments as string.
    /// </summary>
    /// <returns>The as string.</returns>
    /// <param name="argName">Argument name.</param>
    pub fn ArgAsString(&self, key: String) -> String {
        let mut ret = String::from("");

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().clone();
        }

        return ret;
    }

    /// <summary>
    /// Arguments as long.
    /// </summary>
    /// <returns>The as long.</returns>
    /// <param name="argName">Argument name.</param>
    pub fn ArgAsLong(&self, key: String) -> i64 {
        let mut ret = -1;

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().parse::<i64>().unwrap();
        }

        return ret;
    }

    /// <summary>
    /// Arguments as double.
    /// </summary>
    /// <returns>The as double.</returns>
    /// <param name="argName">Argument name.</param>
    pub fn ArgAsDouble(&self, key: String) -> f64 {
        let mut ret = -1.0;

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().parse::<f64>().unwrap();
        }

        return ret;
    }

    /// <summary>
    /// Parses the arguments.
    /// </summary>
    /// <param name="arguments">Arguments.</param>
    /// <param name="defaultArgs">Default arguments.</param>
    pub fn ParseArgs(&mut self, arguments: Vec<String>, default: String) {
        self.ParseDefaults(default);

        for argument in arguments.iter() {
            let words: Vec<&str> = argument.split('=').collect();
            self.args
                .insert(String::from(words[0]), String::from(words[1]));
        }
    }

    /// <summary>
    /// Parses the defaults.
    /// </summary>
    /// <param name="defaultArgs">Default arguments.</param>
    fn ParseDefaults(&mut self, default: String) {
        if default.is_empty() {
            return;
        }

        let arguments: Vec<&str> = default.split(';').collect();

        for argument in arguments.iter() {
            let words: Vec<&str> = argument.split('=').collect();
            self.args
                .insert(String::from(words[0]), String::from(words[1]));
        }
    }
}
