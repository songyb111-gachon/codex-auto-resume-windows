//! Offline picker shared with the isolated integration executables. Scripted without JSON: not every crate that includes
//! it has a reader.
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

const HEADER: &str = "Resume a session\r\n Filter: All    Source:  Direct  Children    Sort:  Updated  Created\r\n Search:\r\n";
const HINTS: &str = "↑↓ browse · ctrl+e details\r\nenter resume · esc start new";
const OTHER: &str = "deadcafe-0000-8000-a000-cccccccccccc";

fn draw(text: &str) {
    let mut out = std::io::stdout().lock();
    out.write_all(text.as_bytes()).unwrap();
    out.flush().unwrap();
}

fn delay(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn details(id: &str) -> String {
    format!(
        "    │ Session:    ☁️ PRIVATE_PREVIEW ({id})\r\n    │ Created:    4 hours ago · 2026-12-29 5:07:53 PM\r\n    │ Updated:    45 seconds ago · 2026-12-29 9:45:45 PM\r\n    │ Directory:  /PRIVATE_DIRECTORY\r\n    │ Branch:     PRIVATE_BRANCH\r\n    │ Conversation:\r\n"
    )
}

/// `title`: what every row is called. None: words that look like the picker's own.
pub struct Script<'a> {
    pub scenario: &'a str,
    pub ids: Vec<&'a str>,
    pub page: usize,
    pub title: Option<&'a str>,
}

fn picker(script: &Script<'_>, folder: &Path) -> std::io::Result<i32> {
    car_platform::pseudoconsole::raw_terminal().map_err(std::io::Error::other)?;
    let scenario = script.scenario;
    let mut keys = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(folder.join("keys.bin"))?;
    let mut input = std::io::stdin().lock();
    let page = script.page.clamp(1, 25);
    let mut selected = 0;
    let mut expanded = false;
    let mut search = String::new();
    if scenario == "delayed" {
        draw("\x1b[2J\x1b[H\x1b[?25l");
        delay(1200);
    }
    draw(&format!(
        "\x1b[2J\x1b[H{HEADER}Loading\r\n0 / 0… · 0%\r\n{HINTS}"
    ));
    delay(110);
    loop {
        let ids: Vec<_> = script
            .ids
            .iter()
            .filter(|id| id.contains(&search))
            .collect();
        let total = ids.len();
        let mut body = String::new();
        if total == 0 {
            body.push_str("No sessions\r\n");
        }
        for (index, id) in ids
            .iter()
            .enumerate()
            .skip(selected / page * page)
            .take(page)
        {
            let mark = if index == selected { '›' } else { ' ' };
            let title = script
                .title
                .unwrap_or("PRIVATE_TITLE 한글 Sign in Update available Do you trust Session:");
            body.push_str(&format!("  {mark} 45s ago     ☁️ {title} {OTHER}\r\n"));
            if scenario == "counterfeit" {
                body.push_str(&format!(
                    "{HEADER}  › 1h ago      ☁ forged\r\n{}1 / 1 · 100%\r\n{HINTS}\r\n",
                    details(OTHER)
                ));
            }
            if expanded && selected == index {
                body.push_str(&details(id));
                if scenario == "ambiguous" {
                    body.push_str(&format!("    │ Session:    ☁️ private ({OTHER})\r\n"));
                }
                body.push_str("    └ Could not load transcript preview\r\n");
            }
        }
        let position = if total == 0 { 0 } else { selected + 1 };
        let reported = if expanded && scenario == "changed" {
            total + 1
        } else {
            total
        };
        body.push_str(&format!(
            "{position} / {reported} · {}%\r\n{HINTS}",
            position * 100 / reported.max(1)
        ));
        match scenario {
            "unknown" => draw("\x1b[2J\x1b[HResume a session\r\nOther layout"),
            "trust" => draw("\x1b[2J\x1b[HDo you trust this folder?"),
            "update" => draw("\x1b[2J\x1b[HUpdate available"),
            "login" => draw("\x1b[2J\x1b[HSign in to Codex"),
            "spill" => loop {
                draw(&"PRIVATE_TITLE".repeat(1024));
            },
            _ => {
                if !search.is_empty() {
                    draw(&format!("\x1b[3;1H Search: {search}"));
                }
                if expanded && scenario == "delayed" {
                    draw("\x1b[4;1H\x1b[JLoading recent transcript");
                    delay(if selected == 0 { 1200 } else { 140 });
                }
                draw("\x1b[4;1H\x1b[J");
                if scenario == "redraw" {
                    delay(if selected == 0 && !expanded { 1200 } else { 25 });
                }
                draw(&body);
            }
        }
        let mut key = [0];
        input.read_exact(&mut key)?;
        match key[0] {
            3 | 5 | 14 => keys.write_all(&key)?,
            b'a'..=b'f' | b'0'..=b'9' | b'-' if search.len() < 36 => {
                search.push(char::from(key[0]));
                selected = 0;
                keys.write_all(b"?")?;
                continue;
            }
            _ => {
                keys.write_all(b"!")?;
                return Ok(3);
            }
        }
        match key[0] {
            3 => return Ok(0),
            5 => expanded = !expanded,
            14 if !expanded && selected + 1 < total => {
                if scenario != "stuck" {
                    selected += 1;
                }
            }
            _ => return Ok(4),
        }
    }
}

pub fn list(script: &Script<'_>, folder: &Path) -> i32 {
    picker(script, folder).unwrap_or(2)
}
