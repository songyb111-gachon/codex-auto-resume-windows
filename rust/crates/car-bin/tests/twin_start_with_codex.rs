//! Rust twin of what seat amend dropped from tests/test_start_with_codex.py on the Rust core (tests/tag_amendments.json
//! class W-d; DECISIONS.md "Two owner answers", 2026-12-01): PlugReasonTests `test_the_mcp_server_asks_for_the_look`
//! (`threading.Thread`'s kwargs: `confirm_seconds=codexstart.CONFIRM_SECONDS`) and StarterThreadTests
//! `test_the_start_for_codex_thread_is_a_daemon` (a finished server waits STARTER_GRACE_SECONDS for the start and never
//! more). Both read a Python thread object the Rust core does not have. Held here, on car-bin's MCP role (src/roles.rs
//! `mcp`) and car-control's constants: only for an installation, the start with Codex runs on a thread of its own beside
//! the handshake and asks `start_for_codex(CONFIRM_SECONDS)` (8 s, the reference's); the finished server waits for it
//! with a timeout of STARTER_GRACE_SECONDS (3 s), never an unbounded join.

#[test]
fn the_mcp_role_asks_for_the_look_on_its_own_thread_and_waits_the_grace_at_most() {
    assert_eq!(car_control::codexstart::CONFIRM_SECONDS, 8.0);
    assert_eq!(car_control::mcp::server::STARTER_GRACE_SECONDS, 3.0);
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("roles.rs"),
    )
    .expect("car-bin's roles.rs");
    let start = source.find("pub fn mcp(").expect("the MCP role");
    let body = &source[start..];
    let body = &body[..body.find("\n}\n").expect("its end")];
    let spawned = body
        .find("spawn_deep(")
        .expect("the start runs on a thread of its own");
    let asked = body
        .find("starter.start_for_codex(car_control::codexstart::CONFIRM_SECONDS)")
        .expect("it asks for the look, with CONFIRM_SECONDS");
    let served = body
        .find(".serve(stdin, io.out)")
        .expect("the server serves");
    let waited = body
        .find("recv_timeout(")
        .expect("a finished server waits with a timeout");
    assert!(spawned < asked && asked < served && served < waited);
    assert!(
        body[waited..].contains("car_control::mcp::server::STARTER_GRACE_SECONDS"),
        "the grace, never more"
    );
    assert!(
        !body.contains(".join()"),
        "never an unbounded wait for the start"
    );
    assert!(
        body[..spawned].contains("home.is_some().then("),
        "only for an installation (a home)"
    );
}
