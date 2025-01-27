pub mod Environment;

pub mod Functions {
    use anyhow::Result;
    use std::{
        fs::File,
        io::{self, Read, Write},
        ops::Deref,
        path::Path,
        sync::Mutex,
    };

    use crate::Logging::{self, Logger::Log};

    pub fn to_static_str(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    pub fn readfiletobytes(path: impl AsRef<Path>) -> Result<Vec<u8>> {
        let ref f = File::open(path)?;
        let mutFile = Mutex::new(f);
        let mut file = mutFile.lock().unwrap();

        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        Ok(buf)
    }

    pub fn readfiletostring(path: impl AsRef<Path>) -> Result<String> {
        let ref f = File::open(path)?;
        let mutFile = Mutex::new(f);
        let mut file = mutFile.lock().unwrap();

        let mut strData = String::new();
        file.read_to_string(&mut strData)?;
        Ok(strData)
    }

    pub fn writefilefrombytes(path: impl AsRef<Path>, data: &Vec<u8>) -> io::Result<usize> {
        let ref f = File::create(path)?;
        let mutFile = Mutex::new(f);
        let mut file = mutFile.lock().unwrap();

        let result = file.write(&mut data.to_vec())?;
        Ok(result)
    }

    pub fn writefilefromstring(path: impl AsRef<Path>, data: &String) -> io::Result<usize> {
        writefilefrombytes(path, data.deref().as_bytes().to_vec().as_ref())
    }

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
