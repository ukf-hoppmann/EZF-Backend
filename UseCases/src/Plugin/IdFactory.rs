pub mod IdFactory {
    use std::sync::{Mutex, OnceLock};

    struct SingletonReader {
        pub inner: Mutex<Vec<i64>>,
    }

    fn getInstance() -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(Vec::new()),
        })
    }

    pub fn CreatePluginId(id: i64) -> bool {
        let s = getInstance();
        let mut vec = s.inner.lock().unwrap();

        let index = vec.iter().enumerate().find(|&i| *i.1 == id);
        let result = index.is_none();
        if result {
            vec.push(id);
        }

        result
    }

    pub fn RemovePluginId(id: i64) -> bool {
        let s = getInstance();
        let mut vec = s.inner.lock().unwrap();

        let index = vec.iter().enumerate().find(|&i| *i.1 == id);
        let result = index.is_some();
        if result {
            let index = index.unwrap().0;
            vec.remove(index);
        }

        result
    }
}
