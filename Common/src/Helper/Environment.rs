#![allow(non_snake_case)]

/// A struct for parsing and storing command-line arguments as key-value pairs.
///
/// # Fields
/// - `args`: A `HashMap` that stores argument keys and their corresponding values as strings.
///
/// # Methods
/// - `new() -> Self`  
///   Creates a new, empty `CommandLine` instance.
///
/// - `ArgAsString(&self, key: String) -> String`  
///   Retrieves the value for the given key as a `String`. Returns an empty string if the key does not exist.
///
/// - `ArgAsLong(&self, key: String) -> i64`  
///   Retrieves the value for the given key as an `i64`. Returns `-1` if the key does not exist or parsing fails.
///
/// - `ArgAsDouble(&self, key: String) -> f64`  
///   Retrieves the value for the given key as a `f64`. Returns `-1.0` if the key does not exist or parsing fails.
///
/// - `ParseArgs(&mut self, arguments: Vec<String>, default: String)`  
///   Parses a vector of argument strings (in the form `"key=value"`) and an optional default string (semicolon-separated `"key=value"` pairs).
///   The default values are parsed first, then overridden by any provided arguments.
///
/// - `ParseDefaults(&mut self, default: String)`  
///   Parses a semicolon-separated string of default `"key=value"` pairs and inserts them into the argument map.
///   If the default string is empty, this method does nothing.
use std::collections::HashMap;

pub struct CommandLine {
    args: HashMap<String, String>,
}

/*
pub struct CommandLine {
    args: HashMap<String, String>,
}
 */
impl CommandLine {
    pub fn new() -> Self {
        Self {
            args: HashMap::new(),
        }
    }

    pub fn ArgAsString(&self, key: String) -> String {
        let mut ret = String::from("");

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().clone();
        }

        return ret;
    }

    pub fn ArgAsLong(&self, key: String) -> i64 {
        let mut ret = -1;

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().parse::<i64>().unwrap();
        }

        return ret;
    }

    pub fn ArgAsDouble(&self, key: String) -> f64 {
        let mut ret = -1.0;

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().parse::<f64>().unwrap();
        }

        return ret;
    }

    pub fn ParseArgs(&mut self, arguments: Vec<String>, default: String) {
        self.ParseDefaults(default);

        for argument in arguments.iter() {
            let words: Vec<&str> = argument.split('=').collect();
            self.args
                .insert(String::from(words[0]), String::from(words[1]));
        }
    }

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
