//! The Dashboard's agreement to put a downloaded archive in its place itself: nothing of it is started out of the folder
//! it was unpacked into. The bootstrap proposes it where the archive says that whoever knows its layout may, and a `no`
//! has it propose the setup program instead, once, as it does to everybody else.
use super::*;
use car_platform::deployment::Folder;

/// Which layout of an archive this Dashboard knows, for the bootstrap to hold against the archive's own word.
pub const PLACES: &str = "CODEX_AUTO_RESUME_DASHBOARD_PLACES";
pub use crate::lines::PLACE;

/// An archive that was proposed, held as it was checked until this is dropped: no folder on the way to it is a link, and
/// none of them can be moved or taken away.
pub struct Placed {
    pub folder: PathBuf,
    /// A version the person picked; otherwise the update of what is there.
    pub picked: bool,
    pub skip_startup: bool,
    _held: Folder,
}

impl Start {
    fn archive(&self, line: &str, temp: &Path) -> Option<Placed> {
        let (path, words) = line.split_once(" -Handover ")?;
        let words = self.words(words)?;
        // Going down and the other edition are what -Force is for, and the new version's own program does both.
        let forced = self.flags.iter().any(|flag| flag == "-Force");
        let more = &words[4..];
        if forced || !matches!(more, [] | ["-SkipStartup"]) {
            return None;
        }
        let folder = self.folder(temp).join("unpacked");
        if !path.eq_ignore_ascii_case(folder.to_str()?) {
            return None;
        }
        let held = Folder::open(&folder).ok()?;
        ordinary(&folder.join("install").join("install.ps1"), true).then_some(Placed {
            folder,
            picked: words[1] == "another",
            skip_startup: !more.is_empty(),
            _held: held,
        })
    }
    /// Pass the suffix following PLACE. `install` is the whole installation, on this thread, or `None` before it has done
    /// anything; its code, which the bootstrap hears too once nothing holds the folder it is to delete.
    pub fn place(
        &self,
        line: &str,
        agreed: bool,
        install: impl FnOnce(&Placed) -> Option<i32>,
        answer: impl FnOnce(&str),
    ) -> Option<i32> {
        self.place_from(line, agreed, &car_platform::setup::temp(), install, answer)
    }
    fn place_from(
        &self,
        line: &str,
        agreed: bool,
        temp: &Path,
        install: impl FnOnce(&Placed) -> Option<i32>,
        answer: impl FnOnce(&str),
    ) -> Option<i32> {
        let free = agreed && !self.asked.load(Ordering::Acquire);
        let proposed = free.then(|| self.archive(line, temp)).flatten();
        let code = proposed.and_then(|placed| install(&placed));
        match code {
            Some(code) => {
                // Nothing of this archive is started after that.
                self.asked.store(true, Ordering::Release);
                answer(&format!("ended {code}"))
            }
            None => answer("no"),
        }
        code
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    /// A download of this run, and the line that proposes it.
    fn unpacked(flags: &str) -> (Scratch, Start, String) {
        let flags = flags.split(' ').map(str::to_owned).collect();
        let start = Start::new(Path::new(r"D:\ExampleUser"), flags, None).unwrap();
        let temp = car_platform::setup::temp().join(format!("car-place-{}", start.token()));
        let folder = start.folder(&temp).join("unpacked");
        fs::create_dir_all(folder.join("install")).unwrap();
        fs::write(folder.join("install").join("install.ps1"), b"exit 0").unwrap();
        let line = format!("{} -Handover ", folder.display());
        (Scratch(temp), start, line)
    }
    /// What became of a proposal: whether the installation was asked for, its code, and the answer.
    fn ask(s: &Scratch, start: &Start, line: &str, code: Option<i32>) -> (bool, String) {
        let (mut asked, mut answer) = (false, String::new());
        let back = start.place_from(
            line,
            true,
            &s.0,
            |_| {
                asked = true;
                code
            },
            |said| answer = said.to_owned(),
        );
        assert_eq!(back, code.filter(|_| asked));
        (asked, answer)
    }

    #[test]
    fn only_this_runs_own_folder_and_only_an_update_of_what_is_there() {
        let (s, start, line) = unpacked("-Update -AskFirst");
        for bad in [
            format!("{line}update -Edition standard -AllowEditionChange"),
            format!("{line}update -Edition standard -DeleteSavedAccounts"),
            format!("{line}update -Edition other"),
            format!("{line}another -Edition standard"),
            format!("{line}update"),
            format!("{line}update -Edition standard").replace("unpacked", "other"),
            format!("{line}update -Edition standard")
                .replace(r"\unpacked", r"\unpacked\..\unpacked"),
            format!("{line}update -Edition standard").replace(start.token(), &"0".repeat(32)),
        ] {
            assert_eq!(
                ask(&s, &start, &bad, Some(0)),
                (false, "no".into()),
                "{bad}"
            );
        }
        let good = format!("{line}update -Edition standard -SkipStartup");
        let mut seen = None;
        let see = |placed: &Placed| {
            seen = Some((placed.picked, placed.skip_startup));
            Some(0)
        };
        assert_eq!(start.place_from(&good, true, &s.0, see, |_| {}), Some(0));
        assert_eq!(seen, Some((false, true)));
        // A version picked in the list: the next one of this edition, and nothing that -Force was needed for.
        let (s, start, line) = unpacked("-Pick 0.6.99 -Edition standard");
        let words = format!("{line}another -Edition standard");
        assert_eq!(ask(&s, &start, &words, Some(0)), (true, "ended 0".into()));
        let (s, start, line) = unpacked("-Pick 0.6.20 -Edition standard -Force");
        let words = format!("{line}another -Edition standard");
        assert_eq!(ask(&s, &start, &words, Some(0)), (false, "no".into()));
    }

    #[test]
    fn a_no_leaves_the_setup_program_to_be_proposed_and_an_installation_does_not() {
        let (s, start, line) = unpacked("-Update");
        let words = format!("{line}update -Edition standard");
        let declined = start.place_from(
            &words,
            false,
            &s.0,
            |_| panic!(),
            |said| assert_eq!(said, "no"),
        );
        assert_eq!(declined, None, "nobody agreed");
        assert_eq!(ask(&s, &start, &words, None), (true, "no".into()));
        assert!(!start.asked.load(Ordering::Acquire));
        assert_eq!(ask(&s, &start, &words, Some(1)), (true, "ended 1".into()));
        assert!(start.asked.load(Ordering::Acquire));
        assert_eq!(ask(&s, &start, &words, Some(0)), (false, "no".into()));
        start.stop(|_| panic!("it was answered"));
    }

    #[test]
    fn the_archive_cannot_be_moved_while_it_is_put_in_its_place_and_can_be_deleted_before_the_answer()
     {
        let (s, start, line) = unpacked("-Update");
        let words = format!("{line}update -Edition standard");
        let folder = start.folder(&s.0);
        let moves = |placed: &Placed| {
            assert!(fs::rename(&placed.folder, folder.join("elsewhere")).is_err());
            assert!(fs::rename(&folder, s.0.join("elsewhere")).is_err());
            Some(0)
        };
        let gone = |_: &str| fs::remove_dir_all(&folder).unwrap();
        assert_eq!(start.place_from(&words, true, &s.0, moves, gone), Some(0));
        // A link where the archive was is not it.
        let (s, start, line) = unpacked("-Update");
        let folder = start.folder(&s.0).join("unpacked");
        let real = s.0.join("real");
        fs::rename(&folder, &real).unwrap();
        if std::os::windows::fs::symlink_dir(&real, &folder).is_ok() {
            let words = format!("{line}update -Edition standard");
            assert_eq!(ask(&s, &start, &words, Some(0)), (false, "no".into()));
        }
    }
}
