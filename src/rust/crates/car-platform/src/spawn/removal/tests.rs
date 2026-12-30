use super::note::Roots;
use super::*;
use std::io::Write;
use std::time::{Duration, Instant};

/// A folder of the test's own, gone with it.
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(crate::random::token_hex(16).unwrap());
        fs::create_dir(&path).unwrap();
        Self(crate::setup::long_path(&path).unwrap())
    }
    fn left(&self) -> Vec<String> {
        fs::read_dir(&self.0)
            .unwrap()
            .map(|item| item.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The two folders of an uninstall, and a name for its copy.
struct Place {
    scratch: Scratch,
    temp: Folder,
    notes: PathBuf,
    leaf: String,
}
impl Place {
    fn new() -> Self {
        let scratch = Scratch::new();
        let (temp, notes) = (scratch.0.join("temp"), scratch.0.join("notes"));
        fs::create_dir(&temp).unwrap();
        fs::create_dir(&notes).unwrap();
        Self {
            temp: Folder::open(&temp).unwrap(),
            scratch,
            notes,
            leaf: format!("{PREFIX}{}", crate::random::token_hex(16).unwrap()),
        }
    }
    fn roots(&self) -> Roots<'_> {
        Roots::open(&self.temp, &self.notes).unwrap()
    }
    fn copy(&self) -> PathBuf {
        self.temp.path().join(&self.leaf)
    }
    fn parent(&self) -> String {
        parent_stamp(self.temp.path()).unwrap()
    }
    fn head(&self) -> String {
        format!("1 {} {}", self.leaf, self.parent())
    }
    fn note(&self, text: &str) {
        let name = format!("{}.pending", self.leaf);
        fresh(&attributes(&self.notes).unwrap(), &name, false)
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    fn left(&self) -> usize {
        [self.temp.path(), &self.notes]
            .iter()
            .map(|path| fs::read_dir(path).unwrap().count())
            .sum()
    }
    fn prepare(&self, exe: &Path) -> io::Result<Temporary> {
        let temp = self.temp.path();
        Temporary::prepare(exe, &self.scratch.0, temp, Some(&self.notes))
    }
}

fn id(path: &Path, dir: bool) -> String {
    stamp(&attributes(path).unwrap(), dir).unwrap()
}

#[test]
fn whatever_a_cut_leaves_the_next_uninstall_clears() {
    // How much of the copy is there, and how much of its note was written.
    for (made, noted) in [
        ("nothing", "nothing"),
        ("nothing", "part"),
        ("nothing", "nuls"),
        ("nothing", "head"),
        ("folder", "head"),
        ("folder", "part of folder"),
        ("folder", "folder"),
        ("image", "folder"),
        ("image", "part of image"),
        ("image", "image"),
        ("content", "image"),
        ("folder", "image"),
        ("nothing", "image"),
    ] {
        let place = Place::new();
        let (copy, head) = (place.copy(), place.head());
        let (mut folder, mut image) = ("0".repeat(40), "0".repeat(40));
        if made != "nothing" {
            fs::create_dir(&copy).unwrap();
            folder = id(&copy, true);
        }
        if made == "image" || made == "content" {
            fs::write(copy.join(PROGRAM), if made == "image" { "" } else { "MZ" }).unwrap();
            image = id(&copy.join(PROGRAM), false);
        }
        place.note(&match noted {
            "nothing" => String::new(),
            "part" => head[..head.len() - 7].to_owned(),
            "nuls" => format!("{}\0\0\0", &head[..9]),
            "head" => head,
            "part of folder" => format!("{head} {}", &folder[..11]),
            "folder" => format!("{head} {folder}"),
            "part of image" => format!("{head} {folder} {}\0", &image[..39]),
            _ => format!("{head} {folder} {image}"),
        });
        place.roots().recover();
        assert_eq!(place.left(), 0, "{made} made, {noted} noted");
    }
}

#[test]
fn what_an_unfinished_note_does_not_know_stays() {
    // A file in a folder that was noted no further than its name.
    let place = Place::new();
    fs::create_dir(place.copy()).unwrap();
    let image = place.copy().join(PROGRAM);
    fs::write(&image, "").unwrap();
    place.note(&place.head());
    place.roots().recover();
    assert!(image.exists() && place.left() == 2);
    // A program with content that was never noted.
    let place = Place::new();
    fs::create_dir(place.copy()).unwrap();
    let image = place.copy().join(PROGRAM);
    fs::write(&image, "other").unwrap();
    place.note(&format!("{} {}", place.head(), id(&place.copy(), true)));
    place.roots().recover();
    assert_eq!(fs::read(&image).unwrap(), b"other");
    // Words this program never writes, and another temporary folder's copy.
    for text in ["2 other", &format!("{} x", place.head()), &{
        format!("1 {} {}", place.leaf, "f".repeat(40))
    }] {
        let place = Place {
            leaf: place.leaf.clone(),
            ..Place::new()
        };
        fs::create_dir(place.copy()).unwrap();
        place.note(text);
        place.roots().recover();
        assert_eq!(place.left(), 2, "{text}");
    }
}

#[test]
fn a_cut_copy_is_removed_only_by_identity() {
    let place = Place::new();
    let path = place.copy();
    let image = path.join(PROGRAM);
    fs::create_dir(&path).unwrap();
    fs::write(&image, b"old").unwrap();
    place.note(&format!(
        "{} {} {}",
        place.head(),
        id(&path, true),
        id(&image, false)
    ));
    let roots = place.roots();
    let other = place.scratch.0.join("other");
    fs::rename(&image, &other).unwrap();
    fs::write(&image, b"other").unwrap();
    roots.recover();
    assert_eq!(fs::read(&image).unwrap(), b"other");
    fs::remove_file(&image).unwrap();
    fs::rename(&other, &image).unwrap();
    let moved = place.scratch.0.join("moved");
    fs::rename(&path, &moved).unwrap();
    fs::create_dir(&path).unwrap();
    fs::rename(moved.join(PROGRAM), &image).unwrap();
    roots.recover();
    assert_eq!(fs::read(&image).unwrap(), b"old");
    fs::rename(&image, moved.join(PROGRAM)).unwrap();
    fs::remove_dir(&path).unwrap();
    fs::rename(moved, &path).unwrap();
    let sibling = path.join("other");
    fs::write(&sibling, b"other").unwrap();
    assert!(roots.retry(&place.leaf).is_err());
    assert_eq!(fs::read(&image).unwrap(), b"old");
    fs::remove_file(sibling).unwrap();
    roots.recover();
    assert_eq!(place.left(), 0);
}

#[test]
fn a_second_link_disqualifies_the_copy() {
    let path = std::env::temp_dir().join(crate::random::token_hex(16).unwrap());
    fs::create_dir(&path).unwrap();
    let image = path.join(PROGRAM);
    fs::write(&image, b"original").unwrap();
    let alias = path.join("alias");
    fs::hard_link(&image, &alias).unwrap();
    let read = attributes(&image).unwrap();
    assert!(stamp(&read, false).is_err());
    drop(read);
    fs::remove_file(alias).unwrap();
    fs::remove_file(image).unwrap();
    fs::remove_dir(path).unwrap();
}

#[test]
fn a_second_link_to_the_installed_program_is_no_refusal() {
    let temp = std::env::temp_dir().join(crate::random::token_hex(16).unwrap());
    fs::create_dir(&temp).unwrap();
    let installed = temp.join("installed.exe");
    fs::write(&installed, b"program").unwrap();
    fs::hard_link(&installed, temp.join("second.exe")).unwrap();
    let copy = Temporary::prepare(&installed, &temp, &temp, None).unwrap();
    let image = PathBuf::from(&copy.plan.argv()[0]);
    assert_eq!(fs::read(&image).unwrap(), b"program");
    let alias = temp.join("alias.exe");
    fs::hard_link(&image, &alias).unwrap();
    assert!(copy.pair.verify_transfer(&image, &copy.parent_id).is_err());
    fs::remove_file(alias).unwrap();
    copy.pair.verify_transfer(&image, &copy.parent_id).unwrap();
    drop(copy);
    assert!(!image.exists());
    assert_eq!(fs::read(&installed).unwrap(), b"program");
    fs::remove_dir_all(temp).unwrap();
}

/// A copy of this test program, started as Windows starts the uninstaller's to run `test`, and ended.
fn run_copy(place: &Place, test: &str) {
    let copy = place.prepare(&std::env::current_exe().unwrap()).unwrap();
    let image = copy.plan.argv()[0].clone();
    let plan = Spawn::new([&image, "--exact", &format!("spawn::removal::tests::{test}")])
        .with_cwd(Path::new(&image).parent().unwrap())
        .with_program_quoted();
    let mut child = None;
    copy.launch_with(|note| {
        child = Some(copy.pair.hand(plan, note, Some(&copy.parent_id))?);
        Ok(1)
    })
    .unwrap();
    // While a copy lives, no other uninstall takes anything of it.
    place.roots().recover();
    assert_eq!(place.left(), 2);
    drop(copy);
    let end = child.unwrap().wait_timeout(Duration::from_secs(60));
    assert!(end.unwrap().unwrap().success());
}

#[test]
fn a_finished_uninstall_leaves_nothing_in_either_folder() {
    if std::env::var_os(PAIR).is_some() {
        let cleanup = Cleanup::receive().unwrap();
        assert!(cleanup.recorded());
        assert!(cleanup.finish().is_err() || !guarded());
        // A listed start gets the holder past the launch guard, which keeps
        // the product's own programs from a test.
        return cleanup
            .hand_over(|pair, plan, note| pair.hand(plan, note, None))
            .unwrap();
    }
    let place = Place::new();
    run_copy(
        &place,
        "a_finished_uninstall_leaves_nothing_in_either_folder",
    );
    assert_eq!(place.left(), 2);
    let start = Instant::now();
    while place.left() > 0 && start.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(place.left(), 0);
}

#[test]
fn a_copy_that_ends_before_its_removal_keeps_its_note() {
    if std::env::var_os(PAIR).is_some() {
        assert!(Cleanup::receive().unwrap().recorded());
        std::process::exit(0);
    }
    let place = Place::new();
    run_copy(&place, "a_copy_that_ends_before_its_removal_keeps_its_note");
    assert_eq!(fs::read_dir(&place.notes).unwrap().count(), 1);
    place.roots().recover();
    assert_eq!(place.left(), 0);
}

#[test]
fn a_refused_holder_keeps_the_note_and_a_started_one_takes_it() {
    let exe = std::env::current_exe().unwrap();
    for refused in [true, false] {
        let place = Place::new();
        let copy = place.prepare(&exe).unwrap();
        let mut held = None;
        copy.launch_with(|note| {
            let transfer = format!(
                "{} {} {} {}",
                copy.pair.image.as_raw_handle() as usize,
                copy.pair.folder.as_raw_handle() as usize,
                note.unwrap().as_raw_handle() as usize,
                copy.parent_id
            );
            held = Some(Cleanup::checked(
                copy.plan.argv()[0].clone().into(),
                &transfer,
            )?);
            Ok(1)
        })
        .unwrap();
        drop(copy);
        let cleanup = held.unwrap();
        assert!(cleanup.recorded());
        assert_eq!(cleanup.root(), place.temp.path());
        let ended = cleanup.hand_over(|pair, plan, note| {
            assert!(plan.argv()[0].ends_with(r"\ping.exe") && note.is_some());
            if refused {
                return Err(ErrorKind::PermissionDenied.into());
            }
            // Any child will do: this one holds nothing.
            let _ = pair;
            super::super::SystemStarter
                .start_with_handles(&plan, false, &[])
                .map_err(io::Error::other)
        });
        assert_eq!(ended.is_err(), refused);
        drop(cleanup);
        assert_eq!(place.left(), usize::from(refused));
        place.roots().recover();
        assert_eq!(place.left(), 0);
    }
}

#[test]
fn a_copy_never_started_or_never_finished_leaves_nothing() {
    let place = Place::new();
    let exe = place.scratch.0.join("installed.exe");
    fs::write(&exe, b"program").unwrap();
    let copy = place.prepare(&exe).unwrap();
    assert_eq!(place.left(), 2);
    assert!(
        copy.launch_with(|_| Err(ErrorKind::PermissionDenied.into()))
            .is_err()
    );
    // A second uninstall at once has a copy of its own.
    let second = place.prepare(&exe).unwrap();
    assert_eq!(place.left(), 4);
    drop(copy);
    assert_eq!(place.left(), 2);
    drop(second);
    assert_eq!(place.left(), 0);
    // A program that cannot be read, as on a full disk one cannot be written.
    let locked = File::open(&exe).unwrap();
    locked.lock().unwrap();
    assert!(place.prepare(&exe).is_err());
    assert_eq!(place.left(), 0);
}

fn guarded() -> bool {
    std::env::var_os(crate::realworld::NO_REAL_LAUNCH).is_some_and(|guard| !guard.is_empty())
}

#[test]
fn copies_of_the_handles_rise_whatever_values_are_free() {
    let scratch = Scratch::new();
    let files: [File; 3] =
        std::array::from_fn(|n| File::create_new(scratch.0.join(n.to_string())).unwrap());
    let mut held: Vec<_> = (0..64)
        .map(|_| inheritable_copy(HANDLE(files[0].as_raw_handle())).unwrap())
        .collect();
    // Free them from the highest down, and from the lowest up.
    for turn in 0..2 {
        while let Some(copy) = held.pop() {
            drop(copy);
        }
        let copies = rising(&files.each_ref()).unwrap();
        let values: Vec<_> = copies.iter().map(|h| h.as_raw_handle() as usize).collect();
        assert!(values.is_sorted() && copies.len() == 3, "{values:?}");
        for (copy, file) in copies.into_iter().zip(&files) {
            let copy = File::from(copy);
            assert_eq!(stamp(&copy, false).unwrap(), stamp(file, false).unwrap());
        }
        if turn == 0 {
            held = (0..64)
                .map(|_| inheritable_copy(HANDLE(files[0].as_raw_handle())).unwrap())
                .collect();
            held.reverse();
        }
    }
}

#[test]
fn a_copy_is_made_and_started_without_its_note() {
    let place = Place::new();
    let exe = place.scratch.0.join("installed.exe");
    fs::write(&exe, b"program").unwrap();
    let missing = place.scratch.0.join("missing");
    for notes in [None, Some(&*missing), Some(&*exe)] {
        let copy = Temporary::prepare(&exe, &exe, place.temp.path(), notes).unwrap();
        let started = copy.launch_with(|note| {
            assert!(note.is_none());
            Ok(42)
        });
        assert_eq!(started.unwrap(), 42);
        let image = Path::new(&copy.plan.argv()[0]);
        let [first, second] = [&copy.pair.image, &copy.pair.folder];
        let transfer = |a: &File, b: &File, note: usize| {
            let text = format!(
                "{} {} {note} {}",
                a.as_raw_handle() as usize,
                b.as_raw_handle() as usize,
                copy.parent_id
            );
            Cleanup::checked(image.to_owned(), &text)
        };
        // No note, no handle, or another file's: the removal goes on.
        for note in [0, 0xFFFF_FFF0, first.as_raw_handle() as usize] {
            assert!(!transfer(first, second, note).unwrap().recorded());
        }
        assert!(transfer(second, first, 0).is_err());
        assert!(copy.pair.verify_transfer(image, "changed").is_err());
        copy.pair.verify_transfer(image, &copy.parent_id).unwrap();
        drop(copy);
        assert_eq!(place.left(), 0);
    }
}

#[test]
fn prefer_a_verified_local_root_to_a_share_or_redirection() {
    let local = std::env::temp_dir().join(crate::random::token_hex(16).unwrap());
    fs::create_dir(&local).unwrap();
    let network = Path::new(r"\\server\share\temporary");
    assert_eq!(choose_root(network, || Some(local.clone())), local);
    assert_eq!(choose_root(network, || None), network);
    let unknown = local.join(crate::random::token_hex(16).unwrap());
    assert_eq!(choose_root(&unknown, || Some(local.clone())), local);
    assert_eq!(choose_root(&local, || panic!()), local);
    fs::remove_dir(local).unwrap();
}

#[test]
fn a_profile_folder_of_windows_or_an_administrator_is_still_the_persons() {
    let user = "S-1-5-21-1-2-3-1001";
    for owner in [user, "S-1-5-18", "S-1-5-32-544"] {
        assert!(location::trusted(owner, user));
    }
    assert!(!location::trusted("S-1-5-21-1-2-3-1002", user));
}

#[test]
fn the_last_resort_copy_keeps_both_identities_and_leaves_nothing() {
    let scratch = Scratch::new();
    let temp = &scratch.0;
    let path = temp.join(format!("{PREFIX}{}", crate::random::token_hex(16).unwrap()));
    let source = temp.join("source");
    fs::write(&source, b"test image").unwrap();
    // A program that cannot be read to its end leaves no part of its copy.
    let mut unread = attributes(&source).unwrap();
    assert!(location::compatible(&path, &mut unread).is_err());
    assert_eq!(scratch.left(), ["source"]);
    let pair = location::compatible(&path, &mut File::open(&source).unwrap()).unwrap();
    let image = path.join(PROGRAM);
    pair.verify_transfer(&image, &parent_stamp(temp).unwrap())
        .unwrap();
    assert_eq!(fs::read(&image).unwrap(), b"test image");
    assert!(fs::rename(&path, temp.join("other")).is_err());
    drop(pair);
    assert_eq!(scratch.left(), ["source"]);
}
