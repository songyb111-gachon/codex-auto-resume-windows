//! Files the three installer entry points can observe before there is a core.
pub use crate::archive::ADVANCED_PACKAGE;
use crate::{Edition, Facts, Words};
use car_machine::json::{self, Value};
use car_platform::{
    registry::{KEY_READ, Open, Root, TYPE_DWORD, Value as Stored, WinRegistry},
    ui::{desktop, screen::Monitor},
};
use car_ui::{
    clock::{Motion, Quiet},
    theme::{Appearance, Design, SystemColours, TextSize, Theme},
};
use std::{fs, os::windows::fs::MetadataExt, path::Path};

pub(crate) fn ordinary(path: &Path, file: bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        m.file_attributes() & 0x400 == 0 && if file { m.is_file() } else { m.is_dir() }
    })
}
pub fn accounts(root: &Path) -> bool {
    let dir = root.join("accounts");
    ordinary(&dir, false)
        && fs::read_dir(dir).is_ok_and(|mut list| {
            list.any(|item| {
                item.is_ok_and(|e| {
                    let p = e.path();
                    p.extension().is_some_and(|s| s.eq_ignore_ascii_case("dat"))
                        && ordinary(&p, true)
                })
            })
        })
}

pub fn edition(app: &Path) -> Edition {
    let src = app.join("src");
    if fs::read_dir(src).is_ok_and(|mut list| {
        list.any(|e| {
            e.is_ok_and(|entry| {
                entry.file_name() == ADVANCED_PACKAGE && entry.path().join("__init__.py").is_file()
            })
        })
    }) {
        Edition::Advanced
    } else {
        Edition::Standard
    }
}
fn small(file: &Path) -> Option<Vec<u8>> {
    (ordinary(file, true) && file.metadata().ok()?.len() <= 64)
        .then(|| fs::read(file).ok())
        .flatten()
}
pub fn version(app: &Path) -> String {
    crate::version(&fs::read_to_string(app.join(".codex-plugin/plugin.json")).unwrap_or_default())
}
/// The installation as it stands, which is all a run that is already decided needs: the Dashboard's own and a handover.
/// The records an interrupted run left are the setup program's to read, before it asks anything (`facts`).
pub fn installed(root: &Path, edition: Edition, to: String) -> Facts {
    let app = root.join("app");
    Facts {
        home: root.to_string_lossy().into_owned(),
        edition,
        version: to,
        installed: app.is_dir().then(|| self::edition(&app)),
        from: version(&app),
        ..Default::default()
    }
}
/// What is new in `version`, out of the changelog in the verified download's `docs`: in the person's language where the
/// release carries it.
pub fn notes(docs: &Path, language: &str, version: &str) -> Option<String> {
    if !docs.is_absolute() {
        return None;
    }
    let own = docs.join(format!("CHANGELOG.{language}.md"));
    let file = if language != "en" && own.is_file() {
        own
    } else {
        docs.join("CHANGELOG.md")
    };
    let text = fs::read_to_string(file).ok()?;
    crate::notes::section(text.trim_start_matches('\u{feff}'), version)
}
pub fn facts(root: &Path, edition: Edition, to: String) -> Facts {
    let app = root.join("app");
    let config = root.join("config");
    let mut facts = Facts {
        accounts: accounts(root),
        ..installed(root, edition, to)
    };
    const PENDING: &str = ".codex-auto-resume-installing";
    let pending = fs::read(root.join(PENDING))
        .ok()
        .and_then(|b| crate::flow::record_text(&b));
    facts.pending(
        pending.as_deref(),
        app.join(PENDING).is_file(),
        app.join(".codex-plugin/plugin.json").is_file(),
    );
    // Get-PendingInstall wins over the removal note. Without a current
    // install record, leftover program files do not identify an upgrade.
    if facts.interrupted.is_none() && ordinary(&root.join(".codex-auto-resume-removing"), true) {
        facts.installed = None;
        facts.from.clear();
    }
    facts.kept(
        small(&config.join("sign-in-left.txt")).as_deref(),
        small(&config.join("edition-left.txt")).as_deref(),
        config.join("advanced").exists(),
    );
    facts
}

pub(crate) fn shortcut(root: &Path) -> bool {
    let Some(path) = car_platform::shortcut::desktop_path() else {
        return false;
    };
    ours(root, &path, &car_platform::shortcut::SystemShell)
}
fn ours(root: &Path, path: &Path, shell: &dyn car_platform::shortcut::Shell) -> bool {
    !root.as_os_str().is_empty()
        && ordinary(path, true)
        && car_platform::shortcut::inside(shell, path, root).unwrap_or(false)
}

#[derive(Default)]
pub(crate) struct Look {
    theme: String,
    design: String,
    reduce: bool,
    language: String,
}
impl Look {
    pub fn read(root: &Path) -> Self {
        let path = root.join("config/settings.json");
        if !path
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 4 * 1024 * 1024)
        {
            return Self::default();
        }
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(Value::Object(m)) = json::from_str(text.trim_start_matches('\u{feff}')) else {
            return Self::default();
        };
        let word = |k: &str| match m.get(k) {
            Some(Value::Str(s)) => s.as_str().unwrap_or_default().to_string(),
            _ => String::new(),
        };
        // SettingsRemove accepts a BOM on the stored language. SoftTheme
        // deliberately ignores the appearance fields in that same file.
        if text.starts_with('\u{feff}') {
            return Self {
                language: word("interface_language"),
                ..Self::default()
            };
        }
        Self {
            theme: word("theme"),
            design: word("design"),
            reduce: m.get("reduce_motion") == Some(&Value::Bool(true)),
            language: word("interface_language"),
        }
    }
    pub fn words(&self, setup: bool) -> Words {
        Words::resolve(
            (!setup).then_some(self.language.as_str()),
            &car_platform::languages::preferred_ui_languages(),
        )
    }
    pub fn display(&self, m: &Monitor) -> (Theme, Motion, f32) {
        let reg = WinRegistry::current_user();
        let appearance = if let Some(
            [
                window,
                window_text,
                window_frame,
                control,
                grey_text,
                highlight,
                highlight_text,
            ],
        ) = desktop::contrast()
        {
            Appearance::Contrast(SystemColours {
                window,
                window_text,
                window_frame,
                control,
                grey_text,
                highlight,
                highlight_text,
            })
        } else if self.theme == "dark"
            || self.theme != "light"
                && matches!(
                    Open::read(
                        &reg,
                        Root::CurrentUser,
                        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                        KEY_READ
                    )
                    .and_then(|k| k.query("AppsUseLightTheme")),
                    Ok((Stored::Int(0), TYPE_DWORD))
                )
        {
            Appearance::Dark
        } else {
            Appearance::Light
        };
        let contrast = matches!(appearance, Appearance::Contrast(_));
        let design = if contrast {
            Design::Soft
        } else {
            Design::named(&self.design).unwrap_or_default()
        };
        let motion = Motion::of(Quiet {
            reduced: self.reduce || self.design == "still",
            animations_off: !desktop::animations(),
            contrast,
            ..Default::default()
        });
        let text = TextSize::new(car_platform::registry_reads::text_size(&reg) as f32);
        (
            Theme::new(appearance, design, None),
            motion,
            Self::scale(m, text),
        )
    }

    fn scale(m: &Monitor, text: TextSize) -> f32 {
        let work = (m.dpi.dips(m.work.w), m.dpi.dips(m.work.h));
        m.dpi.scale() * text.fitting(work, (600., 600.)).factor()
    }
}

#[test]
fn the_desktop_check_asks_only_about_this_installation_and_cannot_write() {
    use car_platform::shortcut::{Ask, DESKTOP_ENV, NoAnswer, SHORTCUT_NAME, Shell};
    assert_eq!(SHORTCUT_NAME, "Codex Auto Resume.lnk");
    assert_eq!(DESKTOP_ENV, "CODEX_AUTO_RESUME_DESKTOP");
    struct Read(i32);
    impl Shell for Read {
        fn ask(&self, ask: &Ask, _: std::time::Duration) -> Result<i32, NoAnswer> {
            let Ask::Read { link, root } = ask else {
                panic!("write requested")
            };
            assert!(link.ends_with(SHORTCUT_NAME));
            assert!(root.ends_with("install"));
            Ok(self.0)
        }
    }
    let folder = crate::folder::Folder::fresh(
        &std::env::temp_dir(),
        &format!(
            "car-v0629-w4a-{}",
            car_platform::random::token_hex(8).unwrap()
        ),
    )
    .unwrap();
    let home = folder.path.join("install");
    fs::create_dir(&home).unwrap();
    let file = folder.path.join(SHORTCUT_NAME);
    assert!(!ours(&home, &file, &Read(0)));
    fs::write(&file, b"").unwrap();
    for code in [0, 1, 3, 4] {
        assert_eq!(ours(&home, &file, &Read(code)), code == 0);
    }
}
#[test]
fn the_installed_look_uses_the_same_file_size_encoding_and_types() {
    let dir = crate::folder::Folder::fresh(
        &std::env::temp_dir(),
        &format!(
            "car-v0629-w4a-{}",
            car_platform::random::token_hex(8).unwrap()
        ),
    )
    .unwrap();
    let root = &dir.path;
    fs::create_dir(root.join("config")).unwrap();
    let file = root.join("config/settings.json");
    let text =
        r#"{"theme":"dark","design":"plain","interface_language":"ko","reduce_motion":true}"#;
    fs::write(&file, text).unwrap();
    let read = Look::read(root);
    assert_eq!(
        (
            read.theme.as_str(),
            read.design.as_str(),
            read.language.as_str()
        ),
        ("dark", "plain", "ko")
    );
    assert!(read.reduce);
    fs::write(&file, format!("\u{feff}{text}")).unwrap();
    let read = Look::read(root);
    assert_eq!(read.language, "ko");
    assert!(read.theme.is_empty() && read.design.is_empty() && !read.reduce);
    fs::write(&file, r#"{"reduce_motion":"true","theme":1}"#).unwrap();
    let read = Look::read(root);
    assert!(!read.reduce && read.theme.is_empty());
    fs::write(&file, format!("{text}{}", " ".repeat(4 * 1024 * 1024))).unwrap();
    assert!(Look::read(root).theme.is_empty());
}

#[cfg(test)]
fn records(name: &str, value: &str, check: impl Fn(&crate::Flow)) {
    let dir = crate::folder::Folder::fresh(
        &std::env::temp_dir(),
        &format!(
            "car-v0629-w2c-{}",
            car_platform::random::token_hex(8).unwrap()
        ),
    )
    .unwrap();
    let root = &dir.path;
    fs::create_dir_all(root.join("config/advanced")).unwrap();
    let marked = format!("\u{feff}{value}\r\n");
    for bytes in [
        value.as_bytes().to_vec(),
        marked.as_bytes().to_vec(),
        marked.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        marked.encode_utf16().flat_map(u16::to_be_bytes).collect(),
    ] {
        fs::write(root.join("config").join(name), bytes).unwrap();
        check(&crate::Flow::setup(
            facts(root, Edition::Advanced, "2".into()),
            &[],
        ));
    }
}
#[test]
fn kept_sign_in_records() {
    records("sign-in-left.txt", "off", |f| {
        assert!(f.switches(&[]).contains(&"-SkipStartup".into()))
    });
}
#[test]
fn kept_edition_records() {
    records("edition-left.txt", "advanced", |f| {
        assert!(f.choices_come_back())
    });
}
#[test]
fn interrupted_removal_keeps_sign_in_off_but_pending_install_wins() {
    let dir = crate::folder::Folder::fresh(
        &std::env::temp_dir(),
        &format!(
            "car-v0629-w2c-{}",
            car_platform::random::token_hex(8).unwrap()
        ),
    )
    .unwrap();
    let root = &dir.path;
    fs::create_dir_all(root.join("app/.codex-plugin")).unwrap();
    fs::create_dir(root.join("config")).unwrap();
    fs::write(
        root.join("app/.codex-plugin/plugin.json"),
        br#"{"version":"1"}"#,
    )
    .unwrap();
    fs::write(root.join("config/sign-in-left.txt"), "off\r\n").unwrap();
    fs::write(root.join(".codex-auto-resume-removing"), "").unwrap();
    let flow = || crate::Flow::setup(facts(root, Edition::Standard, "1".into()), &[]);
    assert!(!flow().upgrade());
    assert!(flow().switches(&[]).contains(&"-SkipStartup".into()));
    let pending = ".codex-auto-resume-installing";
    fs::write(root.join(pending), "standard stopped on 1").unwrap();
    assert!(!flow().upgrade());
    fs::write(root.join("app").join(pending), "").unwrap();
    assert!(flow().upgrade());
}
#[test]
fn kept_settings_pending_marker_and_installation_are_separate() {
    let folder = crate::folder::Folder::fresh(
        &std::env::temp_dir(),
        &format!(
            "car-v0629-w4a-{}",
            car_platform::random::token_hex(8).unwrap()
        ),
    )
    .unwrap();
    let root = &folder.path;
    for dir in ["app/src", "accounts", "config/advanced"] {
        fs::create_dir_all(root.join(dir)).unwrap()
    }
    assert!(!accounts(root));
    let dir = root.join("accounts");
    for file in [".owned-by-codex-auto-resume", "switch.intent"] {
        fs::write(dir.join(file), b"").unwrap();
    }
    fs::create_dir(dir.join("scratch-1")).unwrap();
    fs::write(dir.join("scratch-1/sample.dat"), b"").unwrap();
    fs::create_dir(dir.join("directory.dat")).unwrap();
    assert!(!accounts(root));
    fs::write(root.join("accounts/sample.DAT"), b"").unwrap();
    fs::write(root.join("config/sign-in-left.txt"), b"off\n").unwrap();
    fs::write(root.join("config/edition-left.txt"), b"advanced").unwrap();
    fs::write(
        root.join(".codex-auto-resume-installing"),
        b"first upgrade on 1",
    )
    .unwrap();
    let f = facts(root, Edition::Standard, "2".into());
    assert!(f.accounts && f.choices_left);
    assert_eq!(f.sign_in_left, Some(false));
    assert_eq!(f.installed, Some(Edition::Standard));
    assert!(f.interrupted.is_some());
    let module = root.join("app/src").join(ADVANCED_PACKAGE);
    fs::create_dir(&module).unwrap();
    fs::write(module.join("__init__.py"), b"").unwrap();
    assert_eq!(edition(&root.join("app")), Edition::Advanced);
}

#[test]
fn setup_takes_its_scale_from_the_monitor_under_the_pointer() {
    use car_platform::ui::{Pixels, dpi::Dpi, screen::Screens};
    let mut screens = Screens::default();
    for (i, dpi) in [96, 120, 144, 168, 192].into_iter().enumerate() {
        let whole = Pixels::new(i as i32 * 3200, 0, 3200, 3000);
        screens.0.push(Monitor {
            dpi: Dpi::new(dpi),
            first: i == 0,
            whole,
            work: whole,
        });
    }
    for (i, display) in [1., 1.25, 1.5, 1.75, 2.].into_iter().enumerate() {
        let pointer = Pixels::new(i as i32 * 3200 + 1, 50, 1, 1);
        let monitor = screens.of(pointer).unwrap();
        for factor in [1., 1.5, 2.25] {
            assert_eq!(
                Look::scale(monitor, TextSize::new(factor)),
                display * factor
            );
        }
    }
}
