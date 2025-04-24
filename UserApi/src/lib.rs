#![allow(non_snake_case)]

pub mod ApiHelper;
pub mod RestApi;
pub(crate) mod Tests;

#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;

pub mod MainConfigFactory {
    use std::sync::{Mutex, OnceLock};
    use Entities::Data::ConfigCore::MainConfig;

    struct SingletonReader {
        inner: Mutex<MainConfig>,
    }

    ///Function to create the singelton for the configuration
    ///
    /// # Arguemnts
    ///
    /// * `contents` - as `String` that is the content of the configuration-file
    ///
    /// # Return
    ///
    /// * `SingletonReader`
    fn getInstance(config: Option<&MainConfig>) -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(config.unwrap().clone()),
        })
    }

    pub fn createInstance(config: &MainConfig) {
        getInstance(Some(config));
    }

    pub fn getConfig() -> MainConfig {
        let s = getInstance(None);
        let data = s.inner.lock().unwrap();

        data.clone()
    }
}
