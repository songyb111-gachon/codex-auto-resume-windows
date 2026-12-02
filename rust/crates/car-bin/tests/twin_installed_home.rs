//! Rust twin of what seat amend dropped from tests/test_single_rules.py on the Rust core (tests/tag_amendments.json
//! class W-d; DECISIONS.md "Two owner answers", 2026-12-01): InstalledHomeTests
//! `test_the_bridge_and_the_mcp_server_find_the_same_home` reads the home the bridge's and the MCP server's `Control`
//! mock was made with, which no output of the Rust product says (seat coreharness round 3). Held here: car-config's
//! `installed_home` answers the folder above `app` for an installed copy and nothing for a checkout, and car-bin's
//! bridge and MCP roles both take that answer where no `--home` is given (src/roles.rs).

use car_config::paths::installed_home;

#[test]
fn an_installed_copy_keeps_its_state_one_level_above_app_and_a_checkout_is_its_own_home() {
    assert_eq!(
        installed_home(r"C:\Users\ExampleUser\.codex-auto-resume\app").as_deref(),
        Some(r"C:\Users\ExampleUser\.codex-auto-resume")
    );
    assert_eq!(
        installed_home(r"C:\Users\ExampleUser\.codex-auto-resume\checkout"),
        None
    );
}

#[test]
fn the_bridge_and_the_mcp_server_find_the_same_home() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("roles.rs"),
    )
    .expect("car-bin's roles.rs");
    for role in ["pub fn bridge(", "pub fn mcp("] {
        let start = source.find(role).expect("the role");
        let body = &source[start..];
        let body = &body[..body.find("\n}\n").expect("its end")];
        let named = body.find(".get(\"home\")").expect("the --home given");
        let found = body
            .find(".or_else(|| installed_home(machine));")
            .expect("else the installed home");
        let made = body
            .find("machine.paths(home.as_deref())")
            .expect("the paths of that home");
        assert!(named < found && found < made, "{role}");
    }
    assert!(source.contains(
        "fn installed_home(machine: &Machine) -> Option<String> {\n    car_config::paths::installed_home(&machine.project_root)\n}"
    ));
}
