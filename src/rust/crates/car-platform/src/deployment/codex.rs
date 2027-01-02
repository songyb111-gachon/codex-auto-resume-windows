//! Discovery used by both setup preflight and the installation transaction.
use crate::kernel::PackageRecord;
use std::path::{Path, PathBuf};

pub const CODEX_APP_NAME: &str = "OpenAI.Codex";
/// Where Codex's own app puts its engine, `%LOCALAPPDATA%\OpenAI\Codex\bin\<hex>\codex.exe`, both resolved first.
pub fn in_official_bin(program: &Path) -> bool {
    let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|each| !each.is_empty()) else {
        return false;
    };
    in_bin(&Path::new(&local).join(r"OpenAI\Codex\bin"), program)
}
fn in_bin(bin: &Path, program: &Path) -> bool {
    let (Ok(bin), Ok(program)) = (bin.canonicalize(), program.canonicalize()) else {
        return false;
    };
    let Ok(below) = program.strip_prefix(&bin) else {
        return false;
    };
    let names: Vec<_> = below.iter().filter_map(|name| name.to_str()).collect();
    let hex = |name: &str| !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_hexdigit());
    matches!(names[..], [folder, leaf] if hex(folder) && leaf.eq_ignore_ascii_case("codex.exe"))
}
pub fn newest_in_bin() -> Option<String> {
    newest_in_bin_with(false)
}
pub fn newest_in_bin_with(include_hidden: bool) -> Option<String> {
    let bin = PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|each| !each.is_empty())?)
        .join("OpenAI")
        .join("Codex")
        .join("bin");
    newest_under_with(&bin, include_hidden)
}
pub fn newest_under(bin: &Path) -> Option<String> {
    newest_under_with(bin, false)
}
fn newest_under_with(bin: &Path, include_hidden: bool) -> Option<String> {
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};
    std::fs::read_dir(bin)
        .ok()?
        .flatten()
        // Get-ChildItem -Directory without -Force skips hidden and system entries.
        .filter(|entry| {
            include_hidden
                || entry.metadata().is_ok_and(|m| {
                    m.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM).0 == 0
                })
        })
        .map(|entry| entry.path().join("codex.exe"))
        .filter(|path| path.is_file())
        .max_by_key(|path| path.metadata().and_then(|data| data.modified()).ok())
        .map(|path| path.to_string_lossy().into_owned())
}
/// install.ps1's Get-CodexCli on the packages of the app's family (which `package_records` was asked for): those with
/// the app's name, a folder, installed from the Store - its `SignatureKind -eq 'Store' -and -not IsDevelopmentMode` - and
/// whose status Windows calls OK (`ok`, its `Status -eq 'Ok'`); exactly one, or none. A package install.ps1 would pass over
/// is passed over here, so the home is never claimed for a Codex the installer then does not find.
pub fn store_package(
    mut packages: Vec<PackageRecord>,
    ok: impl Fn(&str) -> bool,
) -> Option<PackageRecord> {
    packages.retain(|each| {
        each.from_store()
            && each.name() == CODEX_APP_NAME
            && !each.root.trim().is_empty()
            && ok(&each.full_name)
    });
    if packages.len() == 1 {
        packages.pop()
    } else {
        None
    }
}
pub fn package_engine(package: &PackageRecord) -> PathBuf {
    Path::new(&package.root).join(r"app\resources\codex.exe")
}

/// `codex_exe` with its telemetry off (STANDARDS C10): the start of every command line of Codex's that ours make.
pub fn telemetry_off(codex_exe: &str) -> Vec<String> {
    [
        codex_exe,
        "-c",
        "analytics.enabled=false",
        "-c",
        "otel.exporter=\"none\"",
        "-c",
        "otel.trace_exporter=\"none\"",
        "-c",
        "otel.metrics_exporter=\"none\"",
        "-c",
        "otel.log_user_prompt=false",
        "-c",
        "chatgpt_base_url=\"https://chatgpt.com/backend-api/\"",
    ]
    .iter()
    .map(|each| (*each).to_owned())
    .collect()
}

/// Both the outer support check and the transaction use the same child
/// environment. The timeout and disposition of the streams differ.
pub fn plugin_request(
    engine: &str,
    words: impl IntoIterator<Item = String>,
) -> crate::spawn::Spawn {
    let mut argv = telemetry_off(engine);
    argv.push("plugin".into());
    argv.extend(words);
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("OTEL_SDK_DISABLED"))
        .collect();
    env.push(("OTEL_SDK_DISABLED".into(), "true".into()));
    crate::spawn::Spawn::new(argv).with_env(env)
}

#[cfg(test)]
mod tests {
    use super::in_bin;

    #[test]
    fn only_codex_in_a_build_folder_of_its_own_bin_is_where_codex_puts_it() {
        let root = std::env::temp_dir().join(format!("car-official-bin-{}", std::process::id()));
        let bin = root.join("bin");
        for (place, ours) in [
            (r"bin\0af9\codex.exe", true),
            (r"bin\0af9\CODEX.EXE", true),
            (r"bin\builds\codex.exe", false),
            (r"bin\0af9\sub\codex.exe", false),
            (r"bin\0af9\other.exe", false),
            (r"bin\codex.exe", false),
            (r"elsewhere\0af9\codex.exe", false),
        ] {
            let program = root.join(place);
            std::fs::create_dir_all(program.parent().unwrap()).unwrap();
            std::fs::write(&program, "codex").unwrap();
            assert_eq!(in_bin(&bin, &program), ours, "{place}");
        }
        let round = bin.join(r"0af9\..\..\elsewhere\0af9\codex.exe");
        assert!(!in_bin(&bin, &round));
        assert!(!in_bin(&bin, &bin.join(r"0af9\gone.exe")));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
