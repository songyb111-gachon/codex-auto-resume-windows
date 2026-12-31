use super::*;

fn prepare(machine: &Machine, global: &Global) -> Result<App, CliError> {
    let mut app = app_of(machine, global)?;
    app.require_settings()?;
    // Only the watcher keeps the log open through rollover.
    app.log = None;
    Ok(app)
}

pub(super) fn cmd_run(machine: &Machine, global: &Global, once: bool, poll: Option<i128>) -> Done {
    let app = prepare(machine, global)?;
    Ok(machine.outside.run_watcher(&app, once, poll))
}

#[test]
fn foreground_does_not_prevent_rotation() {
    let root = std::env::temp_dir().join(format!("car-run-rotation-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let home = root.to_str().unwrap();
    let machine = crate::roles::system_machine();
    let global = Global {
        home: Some(home),
        codex_home: Some(home),
        codex_exe: None,
        quiet: true,
        command: "run",
    };
    let app = prepare(&machine, &global).unwrap();
    let file = app.paths.path(Which::LogFile);
    // A temporary folder may be named in the short form, and the log's path is the long one.
    let long = |path: &std::path::Path| std::fs::canonicalize(path).unwrap();
    assert!(file.is_file() && long(file).starts_with(long(&root)));
    let rotated = std::fs::rename(file, file.with_extension("log.1"));
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
    rotated.expect("the watcher must be able to rename its active log");
}
