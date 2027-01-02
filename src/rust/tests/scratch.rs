//! A test owns only a directory it created. Keep this field after the last open file.
use std::path::{Path, PathBuf};

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Self {
        let temp = std::env::temp_dir();
        let pid = std::process::id();
        for serial in 0_u64.. {
            let path = temp.join(format!("car-{pid}-{serial}-{name}"));
            match std::fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("create {}: {e}", path.display()),
            }
        }
        unreachable!()
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            let path = self.0.display();
            if std::thread::panicking() {
                eprintln!("remove {path}: {error}");
            } else {
                panic!("remove {path}: {error}");
            }
        }
    }
}
