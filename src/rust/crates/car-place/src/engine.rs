//! The start of Codex for an installation the Dashboard does: held as every start of an engine is, and trusted by what the
//! installed core says of it.

use std::path::Path;

use car_deploy::cores::Asked;
use car_platform::deployment::codex::in_official_bin;
use car_platform::spawn::{Child, Spawn, SpawnError, SystemStarter};

/// `app` is the archive's. Where another account could change the engine, it is held and looked at again until the process
/// is there (car-platform `engine`).
pub(crate) fn start(
    app: &Path,
    home: &Path,
    spawn: &Spawn,
    test: bool,
) -> Result<Child, SpawnError> {
    let trusted = |program: &str| {
        let asked = Asked {
            app,
            home: Some(home),
            words: &["engine-trusted".to_owned(), program.to_owned()],
            environment: &std::env::vars_os().collect::<Vec<_>>(),
        };
        in_official_bin(Path::new(program))
            || crate::installed::answer(&asked).is_some_and(|reply| reply.code == 0)
    };
    let _held = match spawn.argv().first() {
        Some(program) => Some(car_platform::engine::held(program, test, &trusted)?),
        None => None,
    };
    SystemStarter.start_listed_guarded(spawn, test)
}

#[cfg(test)]
mod tests {
    use super::*;
    use car_platform::spawn::Starter;
    use std::fs;
    use std::path::PathBuf;
    use std::time::Duration;

    struct Pc(PathBuf);
    impl Drop for Pc {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn system(name: &str) -> PathBuf {
        Path::new(&std::env::var_os("SystemRoot").unwrap())
            .join("System32")
            .join(name)
    }
    impl Pc {
        /// Codex in a folder of this account alone, and an installed core that says yes to every word: the shell.
        fn new(name: &str) -> Self {
            let root = car_platform::setup::temp()
                .join(format!("car-place-engine-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let pc = Self(root);
            fs::create_dir_all(&pc.0).unwrap();
            // The temporary folder may be open to more than this account. What is made in it from now on is not.
            let own = car_platform::kernel::user_sid().unwrap();
            assert!(car_platform::restart::private_folder(&pc.0, &own));
            for folder in ["codex", r"home\app\bin"] {
                fs::create_dir_all(pc.0.join(folder)).unwrap();
            }
            fs::copy(system("cmd.exe"), pc.codex()).unwrap();
            fs::copy(system("cmd.exe"), pc.core()).unwrap();
            pc
        }
        fn codex(&self) -> PathBuf {
            self.0.join(r"codex\codex.exe")
        }
        fn core(&self) -> PathBuf {
            self.0.join("home").join(crate::CORE)
        }
        fn open_to_everybody(&self) {
            let (icacls, folder) = (system("icacls.exe"), self.0.join("codex"));
            let words = [
                &icacls.to_string_lossy(),
                &folder.to_string_lossy(),
                "/grant",
                "*S-1-1-0:(OI)(CI)(M)",
                "/t",
            ];
            let done = SystemStarter.run(&Spawn::new(words), Duration::from_secs(60));
            assert_eq!(done.unwrap(), 0);
        }
        /// The code Codex ends with, or Windows' own for a start that was refused.
        fn started(&self) -> Result<Option<i32>, Option<i32>> {
            let codex = self.codex();
            let spawn = Spawn::new([&codex.to_string_lossy(), "/c", "exit 7"]);
            match start(&self.0.join("archive"), &self.0.join("home"), &spawn, true) {
                Ok(mut child) => Ok(child.wait().unwrap().code()),
                Err(SpawnError::Os(error)) => Err(error.raw_os_error()),
                Err(other) => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn a_codex_others_can_change_starts_only_where_the_installed_core_trusts_it() {
        let pc = Pc::new("open");
        pc.open_to_everybody();
        assert_eq!(pc.started(), Ok(Some(7)));
        // A core that cannot answer trusts nothing.
        fs::write(pc.core(), "not a program").unwrap();
        assert_eq!(pc.started(), Err(Some(5)));
    }

    #[test]
    fn a_codex_nobody_else_can_change_starts_without_a_question() {
        let pc = Pc::new("own");
        fs::write(pc.core(), "not a program").unwrap();
        assert_eq!(pc.started(), Ok(Some(7)));
    }
}
