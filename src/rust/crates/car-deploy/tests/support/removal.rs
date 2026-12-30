use super::*;
use crate::removal::{Left, everything, names, saved_accounts};
use std::os::windows::fs::OpenOptionsExt;

const TOKEN_NAME: &str = "0123456789abcdef0123456789abcdef";

fn everything_in(tmp: &Scratch) -> Answer<Vec<Left>> {
    let home = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&home, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    everything(&proof, &home)
}
fn junction(at: &Path, to: &Path) {
    let done = Command::new(car_platform::setup::system_cmd().unwrap())
        .creation_flags(0x08000000)
        .args(["/d", "/c", "mklink", "/J"])
        .args([at, to])
        .output()
        .unwrap();
    assert!(done.status.success());
}

#[test]
fn everything_takes_the_folders_set_aside() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put(CONFIG, "");
    let ours = [
        r"config\advanced.rust-20260101121314".to_owned(),
        r"config\advanced.migrating".into(),
        r"config\advanced.migrating.writing".into(),
        format!(r"config\advanced.migrating.retained-{TOKEN_NAME}"),
        format!(r"config\advanced.migrating.writing.retained-{TOKEN_NAME}"),
        format!(".accounts-{TOKEN_NAME}"),
        format!("accounts.retained-{TOKEN_NAME}"),
    ];
    for dir in &ours {
        tmp.put(&format!(r"{dir}\deep\advanced.sqlite"), "words");
    }
    // One digit short, another word, another case, a file and a link of our name.
    let history = format!(r"{}\advanced.sqlite", crate::records::backup::SETTINGS);
    let others = [
        r"config\advanced.rust-2026010112131\mine",
        r"config\advanced.migrating-mine\mine",
        &history,
        r"config\advanced.rust-20260101121315",
        r".accounts-0123\mine",
        r"accounts\saved.dat",
        r"advanced.migrating\mine",
    ];
    for name in others {
        tmp.put(name, "mine");
    }
    assert_eq!(everything_in(&tmp), Ok(vec![]));
    for dir in &ours {
        assert!(!tmp.path(dir).exists(), "{dir}");
    }
    for name in others {
        assert_eq!(fs::read(tmp.path(name)).unwrap(), b"mine", "{name}");
    }
}

#[test]
fn what_stays_is_named_and_a_link_is_never_followed() {
    let target = Scratch::new();
    target.put("advanced.sqlite", "theirs");
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put(CONFIG, "");
    let link = tmp.path(r"config\advanced.migrating");
    junction(&link, &target.0);
    let busy = r"config\advanced.rust-20260101121314";
    tmp.put(&format!(r"{busy}\advanced.sqlite"), "words");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(tmp.path(busy).join("advanced.sqlite"))
        .unwrap();
    let left = everything_in(&tmp).unwrap();
    let mut said = Vec::new();
    names(&left, &mut |m| said.push(m.line().text));
    assert_eq!(left.len(), 2, "{left:?}");
    for path in [&link, &tmp.path(busy)] {
        assert!(
            said.contains(&format!("       {}", path.display())),
            "{said:?}"
        );
    }
    assert!(said.last().unwrap().contains("a link is not followed"));
    assert_eq!(fs::read(target.path("advanced.sqlite")).unwrap(), b"theirs");
    drop(held);
    assert_eq!(
        everything_in(&tmp),
        Ok(vec![Left {
            path: link,
            link: true
        }])
    );
    assert!(!tmp.path(busy).exists());
}

#[test]
fn a_config_that_is_not_proved_ours_is_left_alone() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    let name = r"config\advanced.rust-20260101121314\advanced.sqlite";
    tmp.put(name, "words");
    assert_eq!(everything_in(&tmp), Ok(vec![]));
    assert!(tmp.path(name).exists());
}

#[test]
fn accounts_waiting_for_their_deletion_count_as_kept() {
    let tmp = Scratch::new();
    assert_eq!(saved_accounts(&tmp.folder()), Ok(false));
    tmp.put(r"accounts\.owned-by-codex-auto-resume", "");
    assert_eq!(saved_accounts(&tmp.folder()), Ok(false));
    tmp.put(&format!(r".accounts-{TOKEN_NAME}\one.dat"), "sealed");
    assert_eq!(saved_accounts(&tmp.folder()), Ok(true));
    fs::remove_dir_all(tmp.path(&format!(".accounts-{TOKEN_NAME}"))).unwrap();
    tmp.put(r"accounts\one.DAT", "sealed");
    assert_eq!(saved_accounts(&tmp.folder()), Ok(true));
}
