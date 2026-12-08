//! The MCP launcher's work (`gui/McpLauncher.cs`, retargeted by D18): find the installation, start its core's MCP
//! server, relay the streams, end with the core's code once the input has closed.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::Duration;

use car_platform::spawn::{Spawn, Stream, SystemStarter};

/// `CREATE_NO_WINDOW`.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// `InstallHome()`: the configured installation, else the account's default - `<profile>\.codex-auto-resume`, where the
/// profile is `USERPROFILE`, else the account's profile folder as Windows gives it (`gui/McpLauncher.cs` asked
/// `Environment.GetFolderPath(SpecialFolder.UserProfile)`; std's `home_dir` asks the same `GetUserProfileDirectoryW`,
/// as the hook launcher does). Only where Windows gives none either is it the relative `.codex-auto-resume`, as
/// `Path.Combine("", ...)` made it.
pub fn install_home(env: &dyn Fn(&str) -> Option<String>) -> String {
    for name in ["CODEX_AUTO_RESUME_PLUGIN_HOME", "CODEX_AUTO_RESUME_HOME"] {
        if let Some(found) = env(name).filter(|each| !each.is_empty()) {
            return found;
        }
    }
    let profile = env("USERPROFILE")
        .filter(|each| !each.is_empty())
        .or_else(|| std::env::home_dir().map(|found| found.to_string_lossy().into_owned()))
        .unwrap_or_default();
    PathBuf::from(profile)
        .join(".codex-auto-resume")
        .to_string_lossy()
        .into_owned()
}

/// The core the launcher starts, inside the installation (PLAN 6.1).
pub fn core_of(home: &str) -> PathBuf {
    PathBuf::from(home)
        .join("app")
        .join("bin")
        .join("codex-auto-resume.exe")
}

/// The command line the core is started with.
pub fn arguments(home: &str) -> Vec<String> {
    vec![
        core_of(home).to_string_lossy().into_owned(),
        "mcp".to_owned(),
        "--home".to_owned(),
        home.to_owned(),
    ]
}

fn pump(from: &mut dyn Read, to: &mut dyn Write) {
    let mut buffer = [0u8; 8192];
    loop {
        match from.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(read) => {
                if to
                    .write_all(&buffer[..read])
                    .and_then(|_| to.flush())
                    .is_err()
                {
                    return;
                }
            }
        }
    }
}

/// .NET Framework's `Process.Start` refusal for a file Windows cannot run (ERROR_BAD_EXE_FORMAT 193 and
/// ERROR_EXE_MACHINE_TYPE_MISMATCH 216): `Win32Exception(code, SR.InvalidApplication)`, its own text, not Windows'.
pub const INVALID_APPLICATION: &str =
    "The specified executable is not a valid application for this OS platform.";

/// What `gui/McpLauncher.cs` printed for a start that failed: the exception's `Message` (REVIEW-std N3). For a
/// Windows error that is `Win32Exception.Message` - Windows' message for the code (FormatMessage, the thread's
/// language, as std asks it) with its trailing white space and full stops taken off, "Unknown error (0x<hex>)" where
/// Windows has none - except the two codes above, for which `Process.Start` hands its own sentence. Never the code,
/// never Rust's `Debug` or `os error N` tail.
pub fn start_failure(error: &car_platform::spawn::SpawnError) -> String {
    use car_platform::spawn::SpawnError;
    let SpawnError::Os(error) = error else {
        return error.to_string();
    };
    let Some(code) = error.raw_os_error() else {
        return error.to_string();
    };
    if code == 193 || code == 216 {
        return INVALID_APPLICATION.to_owned();
    }
    let text = error.to_string();
    let tail = format!(" (os error {code})");
    let message = text.strip_suffix(&tail).unwrap_or(&text);
    if message.starts_with("OS Error ") {
        // std's text where FormatMessageW found none.
        return format!("Unknown error (0x{:x})", code as u32);
    }
    message
        .trim_end_matches(|c: char| c <= ' ' || c == '.')
        .to_owned()
}

/// `Console.Error.WriteLine(text)`: in the console's output code page (the ANSI one with no console) and CRLF, as
/// .NET Framework writes a redirected standard error (car-platform `console`; REVIEW-std N3); on a console itself the
/// characters, as std writes them there.
fn say(text: &str) {
    use std::io::IsTerminal;
    let mut stderr = std::io::stderr();
    let _ = if stderr.is_terminal() {
        writeln!(stderr, "{text}")
    } else {
        stderr.write_all(&car_platform::console::error_line(text))
    };
}

fn relay(
    mut from: impl Read + Send + 'static,
    mut to: impl Write + Send + 'static,
) -> JoinHandle<()> {
    std::thread::spawn(move || pump(&mut from, &mut to))
}

fn join_within(handle: JoinHandle<()>, wait: Duration) {
    let deadline = std::time::Instant::now() + wait;
    while !handle.is_finished() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The core's start as gui/McpLauncher.cs's `Process.Start` made it - three redirected streams, no window, the
/// installation's folder, the program in quotes - but with only the core's own three pipes handed down. .NET handed it
/// every inheritable handle of this launcher (`bInheritHandles` TRUE with no list), Codex's pipes to this launcher among
/// them, so a launcher that ended first left Codex waiting for the end of its output until the core ended too
/// (AUDIT-LEFT W5, row 438: an intended difference from v0.6.26).
pub fn spawn_for(argv: Vec<String>, home: &str) -> Spawn {
    Spawn::new(argv)
        .with_program_quoted()
        .with_flags(CREATE_NO_WINDOW)
        .with_streams(Stream::Piped, Stream::Piped, Stream::Piped)
        .with_cwd(home)
}

/// `McpLauncher.Main`: the exit code.
pub fn run() -> i32 {
    let env = |name: &str| std::env::var(name).ok();
    let home = install_home(&env);
    let core = core_of(&home);
    if !core.is_file() || !PathBuf::from(&home).join("app").join("src").is_dir() {
        say(&format!(
            "Codex Auto Resume is not installed at {home}; run its installer, then reload the plugin."
        ));
        return 1;
    }
    let spawn = spawn_for(arguments(&home), &home);
    let mut child = match SystemStarter.start_listed(&spawn) {
        Ok(child) => child,
        Err(error) => {
            say(&format!(
                "Could not start the Codex Auto Resume MCP server: {}",
                start_failure(&error)
            ));
            return 1;
        }
    };
    let output = child
        .stdout
        .take()
        .map(|from| relay(from, std::io::stdout()));
    let errors = child
        .stderr
        .take()
        .map(|from| relay(from, std::io::stderr()));
    if let Some(mut to) = child.stdin.take() {
        pump(&mut std::io::stdin(), &mut to);
        drop(to);
    }
    let code = child
        .wait()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(1);
    for handle in [output, errors].into_iter().flatten() {
        join_within(handle, Duration::from_secs(2));
    }
    code
}
