//! What the installer can delete in a folder it holds.
use car_platform::deployment::Folder;
use std::fs;
use std::path::{Path, PathBuf};

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("car-pins-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_read_only_file_is_deleted_by_its_verified_handle() {
    let tmp = Scratch::new("readonly");
    for name in ["plain", "member"] {
        let file = tmp.0.join(name);
        fs::write(&file, "1").unwrap();
        let mut rights = fs::metadata(&file).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(&file, rights).unwrap();
    }
    let home = Folder::open(&tmp.0).unwrap();
    home.retire(Path::new("plain")).unwrap();
    let proof = home.evidence(Path::new("member")).unwrap();
    home.retire_member(Path::new("member"), &proof).unwrap();
    assert_eq!(fs::read_dir(&tmp.0).unwrap().count(), 0);
}
