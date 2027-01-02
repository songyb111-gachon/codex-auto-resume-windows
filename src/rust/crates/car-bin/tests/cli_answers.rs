//! The parser and the command must agree on omitted arguments and defaults.
mod twin_machine;

use car_bin::{argparse, cli, parsers_gen, roles};
use twin_machine::{Knobs, Recording};

#[test]
fn output_and_exit_codes_include_the_last_line_ending() {
    let place = twin_machine::guards("cli-wire");
    let home = twin_machine::fresh(&place, "home");
    let machine =
        twin_machine::machine(Knobs::new(), Recording::new(), car_watcher::api::null, &[]);
    let check = |words: &[&str], code: i32, stdout: &str, stderr: &str| {
        let args = ["--home", home.to_str().unwrap(), "--quiet"]
            .into_iter()
            .chain(words.iter().copied())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut io = cli::Io {
            out: &mut out,
            err: &mut err,
            silent: false,
        };
        let exit = match argparse::parse_args(parsers_gen::PARSERS, parsers_gen::CLI, &args) {
            Ok(parsed) => cli::run(&machine, &parsed, &mut io),
            Err(exit) => roles::shown(exit, &mut io),
        };
        assert_eq!(
            (exit, out.as_slice(), err.as_slice()),
            (code, stdout.as_bytes(), stderr.as_bytes()),
            "{words:?}"
        );
    };
    check(&["pending"], 0, "no pending interruptions\r\n", "");
    check(&["pending", "--all", "--json"], 0, "[]\r\n", "");
    check(
        &["disable"],
        0,
        "auto-resume disabled: no continuation will be queued until `enable`\r\n",
        "",
    );
    for thread in ["", "null", r#"\ud800"#, "{}"] {
        check(
            &["enable", thread, "--lookback-hours", "-1"],
            1,
            "",
            "error: thread id must be a canonical UUID (never --last or a name)\r\n",
        );
    }
    check(
        &["cancel"],
        2,
        "",
        "usage: auto_resume cancel [-h] thread_id\r\nauto_resume cancel: error: the following arguments are required: thread_id\r\n",
    );
    check(
        &["enable", "--lookback-hours", "2", "--lookback-hours", "4"],
        0,
        "auto-resume enabled (lookback 4.0 h). Start the watcher with: run\r\nnote: no watcher is running; nothing will be resumed until `run` is started\r\n",
        "",
    );
    twin_machine::nothing_else_reached(&place);
}
