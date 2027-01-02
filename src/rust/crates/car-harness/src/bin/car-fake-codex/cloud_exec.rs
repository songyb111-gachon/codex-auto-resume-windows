//! `codex exec resume --cloud --json --skip-git-repo-check <id> -` offline: one scripted end for each place where the
//! real one can end. What the pretend Cloud took is a line in `accepted.log`, so a test counts what was really handed over.
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

const ELSEWHERE: &str = "99999999-2222-8333-a444-555555555555";

fn say(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

fn line(text: &str) {
    say(&format!("{text}\n"));
}

fn delay(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn failed(message: &str) -> i32 {
    line(&format!(
        r#"{{"type":"turn.failed","error":{{"message":"{message}"}}}}"#
    ));
    1
}

pub fn exec(scenario: &str, id: &str, folder: &Path) -> i32 {
    // Before it reads a message: an id it does not take.
    if scenario == "invalid" {
        eprintln!("PRIVATE_ERROR invalid UUID {id}");
        return 1;
    }
    let mut message = String::new();
    if std::io::stdin().read_to_string(&mut message).is_err() || message.is_empty() {
        return 9;
    }
    let started = |id: &str| {
        line(&format!(
            r#"{{"type":"thread.started","thread_id":"{id}"}}"#
        ))
    };
    match scenario {
        "busy" => {
            eprintln!("PRIVATE_ERROR the conversation is active");
            return 1;
        }
        "silent" => return 0,
        "crash" => return 0xC000_0005_u32 as i32,
        "malformed" => {
            line("PRIVATE_TEXT not an event");
            return 1;
        }
        "flood" => loop {
            say(&"PRIVATE_TEXT".repeat(4096));
        },
        "elsewhere" => {
            started(ELSEWHERE);
            delay(30_000);
            return 0;
        }
        _ => started(id),
    }
    match scenario {
        "preflight" => return 1,
        "waits" => delay(30_000),
        _ => {}
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("accepted.log"))
    {
        let _ = writeln!(file, "{id} {}", message.replace('\n', "|"));
    }
    // More than a pipe holds: a reader that leaves standard error alone never sees the turn start.
    eprintln!("{}", "PRIVATE_ERROR ".repeat(20_000));
    line(r#"{"type":"turn.started"}"#);
    match scenario {
        "lost" => return 1,
        "hangs" => delay(30_000),
        "limit" => {
            return failed("PRIVATE usage limit reached. Add credits, or try again at 8:48 AM.");
        }
        "failed" => return failed("PRIVATE_ERROR the environment could not be prepared"),
        "big" => line(&format!(
            r#"{{"type":"item.completed","item":{{"type":"command_execution","aggregated_output":"{}"}}}}"#,
            "PRIVATE_TEXT".repeat(200_000)
        )),
        _ => {}
    }
    let answer = r#"{"type":"item.completed","item":{"type":"agent_message","text":"PRIVATE_TEXT 한글 usage limit"}}"#;
    for piece in answer.as_bytes().chunks(5) {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(piece);
        let _ = out.flush();
    }
    line("");
    // The last line of a program that ends at once has no line end.
    say(r#"{"type":"turn.completed","usage":{"input_tokens":0}}"#);
    i32::from(scenario == "complains")
}
