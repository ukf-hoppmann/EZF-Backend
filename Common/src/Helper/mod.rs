pub mod Environment;

/*
 * This module is used to provide helper functions
 */
pub mod Functions {
    use crate::Logging::{self, Logger::Log};
    use anyhow::Result;
    use std::{
        fs::File,
        io::{self, Read, Write},
        ops::Deref,
        path::Path,
        sync::Mutex,
    };

    /*
     * This function is used to convert a string to a static string
     */
    pub fn to_static_str(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    /*
     * This function is used to get the current target directory
     */
    pub fn getCurrentTargetDir() -> &'static str {
        let mut path = std::env::current_dir()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        path.push("target");
        #[cfg(debug_assertions)]
        path.push("debug");
        #[cfg(not(debug_assertions))]
        path.push("release");
        to_static_str(path.to_str().unwrap().to_string())
    }

    /*
     * This function is used to read a file to bytes
     */
    pub fn readfiletobytes(path: impl AsRef<Path>) -> Result<Vec<u8>> {
        let ref f = File::open(path)?;
        let mutFile = Mutex::new(f);
        let mut file = mutFile.lock().unwrap();

        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        Ok(buf)
    }

    /*
     * This function is used to read a file to string
     */
    pub fn readfiletostring(path: impl AsRef<Path>) -> Result<String> {
        let ref f = File::open(path)?;
        let mutFile = Mutex::new(f);
        let mut file = mutFile.lock().unwrap();

        let mut strData = String::new();
        file.read_to_string(&mut strData)?;
        Ok(strData)
    }

    /*
     * This function is used to write a file from bytes
     */
    pub fn writefilefrombytes(path: impl AsRef<Path>, data: &Vec<u8>) -> io::Result<usize> {
        let ref f = File::create(path)?;
        let mutFile = Mutex::new(f);
        let mut file = mutFile.lock().unwrap();

        let result = file.write(&mut data.to_vec())?;
        Ok(result)
    }

    /*
     * This function is used to write a file from string
     */
    pub fn writefilefromstring(path: impl AsRef<Path>, data: &String) -> io::Result<usize> {
        writefilefrombytes(path, data.deref().as_bytes().to_vec().as_ref())
    }

    /*
     * This function is used to register the logger
     */
    pub fn RegisterLogger(
        logfilename: &str,
        logconfig: &str,
        outputpath: &str,
        level: &str,
    ) -> bool {
        let config = format!(
            "{}={}",
            Logging::LogConstants::PARAM_SERVER_LOGCONFIG,
            logconfig
        );
        let output = format!(
            "{}={}",
            Logging::LogConstants::PARAM_SERVER_LOGOUTPUTPATH,
            outputpath
        );
        let filename = format!(
            "{}={}",
            Logging::LogConstants::PARAM_SERVER_LOGFILENAME,
            logfilename
        );
        let level = format!("{}={}", Logging::LogConstants::PARAM_LOGLEVEL, level);

        let args: Vec<String> = vec![config, output, filename, level];
        Log::RegisterLogger(&args)
    }
}
