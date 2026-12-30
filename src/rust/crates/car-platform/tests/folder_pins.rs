//! What a pinned folder of the installer holds back, and what it can delete.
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
fn a_pinned_folder_keeps_its_name_until_it_is_let_go() {
    let tmp = Scratch::new("rename");
    let (inner, away) = (tmp.0.join("inner"), tmp.0.join("away"));
    fs::create_dir(&inner).unwrap();
    let pin = Folder::open(&inner).unwrap();
    assert!(fs::rename(&inner, &away).is_err(), "renamed under the pin");
    assert!(fs::remove_dir(&inner).is_err(), "removed under the pin");
    // Its contents are still ours to change.
    fs::write(inner.join("one"), "1").unwrap();
    fs::remove_file(inner.join("one")).unwrap();
    drop(pin);
    fs::rename(&inner, &away).unwrap();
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
