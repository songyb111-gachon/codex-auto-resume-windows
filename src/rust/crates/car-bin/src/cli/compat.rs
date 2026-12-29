//! `compat`: the command that prints the engine's compatibility verdict and its checks.

use super::*;

/// `" ".join(text.split())`.
pub(super) fn words_joined(text: &str) -> String {
    text.split(car_machine::pytext::is_space)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn cmd_compat(
    machine: &Machine,
    global: &Global,
    import: Option<&str>,
    live: bool,
    json: bool,
    io: &mut Io,
) -> Done {
    let app = app_of(machine, global)?;
    if let Some(file) = import {
        let result = app
            .host()
            .compat_import(&app.state_dir(), &Str::from(file), &Value::from("file"))
            .map_err(|raised| CliError(raised.message))?;
        return match report::Import::read(&result) {
            report::Import::Accepted { sequence, cache } => {
                let _ = app.host().signal(Event::Wake, &app.state_dir());
                io.say(&format!(
                    "imported registry data #{} (cache {})",
                    text_of(Some(sequence)),
                    text_of(Some(cache))
                ));
                Ok(EXIT_OK)
            }
            report::Import::Refused(reason) => {
                io.say(&format!(
                    "refused: {}; the existing cache was left as it was",
                    text_of(Some(reason))
                ));
                Ok(EXIT_ERROR)
            }
        };
    }
    let view = if live {
        app.require_settings()?;
        let explicit = app.codex_exe_override.clone().or_else(|| {
            machine
                .env("CODEX_AUTO_RESUME_CODEX_EXE")
                .filter(|each| !each.is_empty())
        });
        app.host()
            .compat_live_view(
                &app.state_dir(),
                &app.codex_home,
                &explicit.map_or(Value::Null, Value::from),
            )
            .map_err(|raised| CliError(raised.message))?
    } else {
        compat_view(&app)
    };
    if json {
        let text = to_string(&view, &Options::wire().indent(2))
            .map_err(|_| CliError("Out of range float values are not JSON compliant".to_owned()))?;
        for line in text.split('\n') {
            io.say(line);
        }
        return Ok(EXIT_OK);
    }
    let report = Report::read(&view)?;
    io.say(&format!(
        "compatibility    : {} ({})",
        report.overall(),
        if report.live() {
            "checked now".to_owned()
        } else {
            report.status(&app)
        }
    ));
    io.say(&format!("engine version   : {}", report.version()?));
    io.say(&format!("reported         : {}", report.reported()));
    if let Some(data) = report.registry()? {
        io.say(&format!("registry data    : {data}"));
    }
    for line in report.capabilities(false)? {
        io.say(&line);
    }
    Ok(EXIT_OK)
}
