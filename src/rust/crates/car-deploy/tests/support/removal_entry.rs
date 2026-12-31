use super::*;
use car_platform::registry::{FakeRegistry, Root, TYPE_SZ};

#[test]
fn historical_and_current_commands_require_this_location_and_this_script() {
    let scratch =
        car_platform::setup::temp().join(format!("car entry 한글 [{}]", std::process::id()));
    std::fs::create_dir(&scratch).unwrap();
    let root = scratch.display().to_string();
    let script = format!(r#""{root}\uninstall\install.ps1""#);
    let gui = format!(r#""{root}\CodexAutoResumeSettings.exe" --uninstall {script}"#);
    let historical = format!("powershell.exe -NoLogo -File {script} -Uninstall");
    let quiet = addremove::uninstall_command(&scratch, true);
    let current = addremove::uninstall_command(&scratch, false);
    let other = scratch.join("other").display().to_string();
    let registry = FakeRegistry::new();
    let key = addremove::key_path("standard");
    let mut wrong = Vec::new();
    for (location, command, silent, expected) in [
        (&root, gui.clone(), &quiet, true),
        (&root, current, &quiet, true),
        (&root, historical.clone(), &quiet, true),
        (
            &root,
            format!("powershell.exe -File {script}"),
            &quiet,
            true,
        ),
        (
            &root,
            historical.replace("powershell.exe", "other.exe"),
            &quiet,
            false,
        ),
        (&root, format!("{gui} extra"), &quiet, false),
        (&root, gui.replace(&root, &other), &quiet, false),
        (&other, gui.clone(), &quiet, false),
        (&root, gui.clone(), &quiet.replace(&root, &other), false),
    ] {
        registry.seed(
            Root::CurrentUser,
            &key,
            &[
                ("InstallLocation", Value::Str(location.clone()), TYPE_SZ),
                ("UninstallString", Value::Str(command.clone()), TYPE_SZ),
                ("QuietUninstallString", Value::Str(silent.clone()), TYPE_SZ),
            ],
        );
        let values = addremove::read(&registry, "standard").unwrap().unwrap();
        if ours(&values, &scratch) != expected {
            wrong.push((command, silent.clone(), expected));
        }
    }
    std::fs::remove_dir(&scratch).unwrap();
    assert!(wrong.is_empty(), "{wrong:?}");
}
