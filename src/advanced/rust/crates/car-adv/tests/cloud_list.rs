use car_adv_codex::codex::cloud_apart::start;
use car_adv_codex::codex::cloud_list::{Coverage, scan};
use car_platform::spawn::{Spawn, Stream, SystemStarter};
use std::fs;
use std::path::{Path, PathBuf};

#[path = "../../../../../rust/crates/car-harness/src/bin/car-fake-codex/cloud.rs"]
mod cloud;

const FIRST: &str = "11111111-2222-8333-a444-555555555555";
const SECOND: &str = "22222222-2222-8333-a444-555555555555";
const THIRD: &str = "33333333-2222-8333-a444-555555555555";
const SECRETS: [&str; 8] = [
    "PRIVATE_TITLE",
    "PRIVATE_PREVIEW",
    "PRIVATE_DIRECTORY",
    "PRIVATE_BRANCH",
    FIRST,
    SECOND,
    THIRD,
    "deadcafe-0000-8000-a000-cccccccccccc",
];

fn fake(folder: &Path) -> i32 {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args != ["resume", "--cloud", "--all"]
        || std::env::var("OTEL_SDK_DISABLED").as_deref() != Ok("true")
        || std::env::var_os("OPENAI_API_KEY").is_some()
        || std::env::var_os("CODEX_API_KEY").is_some()
        || std::env::var_os("CODEX_HOME") != std::env::var_os("EXPECTED_HOME")
        || fs::read_dir(".").unwrap().next().is_some()
        || !std::io::IsTerminal::is_terminal(&std::io::stderr())
    {
        return 7;
    }
    let scenario = fs::read_to_string(folder.join("scenario")).unwrap();
    let ids = if scenario == "empty" {
        vec![]
    } else {
        vec![FIRST, SECOND, FIRST, THIRD]
    };
    cloud::list(
        &serde_json::json!({"scenario":scenario,"page":2,"ids":ids}),
        folder,
    )
}

fn clean(bytes: &[u8]) {
    for secret in SECRETS {
        assert!(
            !bytes.windows(secret.len()).any(|s| s == secret.as_bytes()),
            "private data was written"
        );
    }
}

fn inspect(path: &Path) {
    for entry in fs::read_dir(path).unwrap() {
        let file = entry.unwrap().path();
        if file.is_dir() {
            inspect(&file);
        } else if !file.ends_with("codex.exe") {
            clean(&fs::read(file).unwrap());
        }
    }
}

fn exercise(root: &Path) {
    use Coverage::*;
    let folder = root.join("OpenAI/Codex/bin/abc");
    fs::create_dir_all(&folder).unwrap();
    let program = folder.join("codex.exe");
    fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
    let system = car_codex::system::Platform::new();
    let home = root.join("home");
    fs::create_dir(&home).unwrap();
    let keys = folder.join("keys.bin");
    let all = &[5u8, 5, 14, 5, 5, 14, 5, 5, 14, 5, 5, 3][..];
    for (scenario, coverage, ids, expected) in [
        ("stopped", Stopped, vec![], &[][..]),
        ("redraw", Complete, vec![FIRST, SECOND, THIRD], all),
        ("delayed", Complete, vec![FIRST, SECOND, THIRD], all),
        ("empty", Complete, vec![], &[3]),
        ("trust", Incompatible, vec![], &[]),
        ("login", Incompatible, vec![], &[]),
        ("update", Incompatible, vec![], &[]),
        ("unknown", Incompatible, vec![], &[]),
        ("counterfeit", Incompatible, vec![], &[]),
        ("ambiguous", Incompatible, vec![], &[5]),
        ("changed", Partial, vec![], &[5, 5]),
        ("stuck", Partial, vec![FIRST], &[5, 5, 14]),
    ] {
        fs::write(folder.join("scenario"), scenario).unwrap();
        fs::write(&keys, []).unwrap();
        let began = std::time::Instant::now();
        let answer = scan(&system, program.to_str().unwrap(), &home, &start, &|| {
            scenario == "stopped"
        });
        let record = fs::read(&keys).unwrap();
        let found: Vec<_> = answer.rows.iter().map(|row| row.thread()).collect();
        assert_eq!(
            (found, answer.coverage, record.as_slice()),
            (ids, coverage, expected),
            "{scenario}"
        );
        for row in &answer.rows {
            let printed = [row.created(), row.updated()].map(|time| time.unwrap().printed);
            assert_eq!(printed, [Some(1_798_564_073), Some(1_798_580_745)]);
        }
        if !expected.is_empty() {
            assert!(began.elapsed().as_secs() >= 4);
        }
        inspect(root);
    }
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn main() {
    let exe = std::env::current_exe().unwrap();
    if exe.ends_with("codex.exe") {
        std::process::exit(fake(exe.parent().unwrap()));
    }
    if std::env::args().nth(1).as_deref() == Some("reader") {
        exercise(&PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()));
        return;
    }
    let path = std::env::temp_dir().join(car_platform::ipc_pipe::uuid4());
    fs::create_dir(&path).unwrap();
    let scratch = Scratch(path);
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(k, _)| {
            ![
                "LOCALAPPDATA",
                "CODEX_HOME",
                "TEMP",
                "TMP",
                "USERPROFILE",
                "OPENAI_API_KEY",
                "CODEX_API_KEY",
            ]
            .iter()
            .any(|n| k.eq_ignore_ascii_case(n))
        })
        .collect();
    for name in [
        "CAR_NO_REAL_ENGINE",
        "CAR_NO_REAL_NETWORK",
        "CAR_NO_REAL_IPC",
        "OPENAI_API_KEY",
        "CODEX_API_KEY",
    ] {
        env.push((name.into(), "1".into()));
    }
    for name in ["LOCALAPPDATA", "USERPROFILE", "TEMP", "TMP"] {
        env.push((name.into(), scratch.0.as_os_str().into()));
    }
    env.push(("EXPECTED_HOME".into(), scratch.0.join("home").into()));
    let worker = Spawn::new([exe.to_str().unwrap(), "reader"])
        .with_env(env)
        .with_streams(Stream::Null, Stream::Piped, Stream::Piped);
    let output = SystemStarter
        .start_listed_guarded(&worker, true)
        .unwrap()
        .wait_with_output()
        .unwrap();
    clean(&output.stdout);
    clean(&output.stderr);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    inspect(&scratch.0);
}
