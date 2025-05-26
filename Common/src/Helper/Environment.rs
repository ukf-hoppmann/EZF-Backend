#![allow(non_snake_case)]

/// A hash map implemented with quadratic probing and SIMD lookup.
///
/// `HashMap` allows you to store key-value pairs with unique keys. It provides
/// efficient insertion, removal, and lookup operations. Keys are hashed using a
/// hashing algorithm, which determines where the key-value pair is stored in memory.
///
/// # Examples
///
/// ```
/// use std::collections::HashMap;
///
/// let mut map = HashMap::new();
/// map.insert("key", "value");
/// assert_eq!(map.get("key"), Some(&"value"));
/// ```
///
/// # Type Parameters
///
/// * `K`: the type of the keys in the map. Keys must implement the `Eq` and `Hash` traits.
/// * `V`: the type of the values in the map.
///
/// # Performance
///
/// Most operations (insert, remove, lookup) are expected to run in constant time, but
/// worst-case performance can be linear in the number of elements.
///
/// # Notes
///
/// The order of iteration over keys and values is not guaranteed and may change as
/// elements are added or removed.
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
