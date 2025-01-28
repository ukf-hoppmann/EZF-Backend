#![allow(non_snake_case)]

use std::collections::HashMap;

/*
pub struct CommandLine {
    args: HashMap<String, String>,
}
 */
pub struct CommandLine {
    args: HashMap<String, String>,
}

/*
pub struct CommandLine {
    args: HashMap<String, String>,
}
 */
impl CommandLine {
    /*
    pub fn new(arguments: Vec<String>, default: String) -> Self {
        let mut commandLine = CommandLine {
            args: HashMap::new(),
        };

        commandLine.ParseArgs(arguments, default);

        return commandLine;
     */
    pub fn new() -> Self {
        Self {
            args: HashMap::new(),
        }
    }

    /*
    pub fn new() -> Self {
        Self {
            args: HashMap::new(),
        }
     */
    pub fn ArgAsString(&self, key: String) -> String {
        let mut ret = String::from("");

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().clone();
        }

        return ret;
    }

    /*
    pub fn ArgAsLong(&self, key: String) -> i64 {
        let mut ret = -1;

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().parse::<i64>().unwrap();
        }

        return ret;
     */
    pub fn ArgAsLong(&self, key: String) -> i64 {
        let mut ret = -1;

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().parse::<i64>().unwrap();
        }

        return ret;
    }

    /*
    pub fn ArgAsDouble(&self, key: String) -> f64 {
        let mut ret = -1.0;

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().parse::<f64>().unwrap();
        }

        return ret;
     */
    pub fn ArgAsDouble(&self, key: String) -> f64 {
        let mut ret = -1.0;

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().parse::<f64>().unwrap();
        }

        return ret;
    }

    /*
    pub fn ArgAsBool(&self, key: String) -> bool {
        let mut ret = false;

        if self.args.contains_key(&key) {
            ret = self.args.get(&key).unwrap().parse::<bool>().unwrap();
        }

        return ret;
     */
    pub fn ParseArgs(&mut self, arguments: Vec<String>, default: String) {
        self.ParseDefaults(default);

        for argument in arguments.iter() {
            let words: Vec<&str> = argument.split('=').collect();
            self.args
                .insert(String::from(words[0]), String::from(words[1]));
        }
    }

    /*
    pub fn ParseDefaults(&mut self, default: String) {
        if default.is_empty() {
            return;
        }

        let arguments: Vec<&str> = default.split(';').collect();

        for argument in arguments.iter() {
            let words: Vec<&str> = argument.split('=').collect();
            self.args
                .insert(String::from(words[0]), String::from(words[1]));
        }
     */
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
