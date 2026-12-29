//! Read only the selected command's options. Validation that can fail stays
//! with the operation, after its usual checks of the home and settings.

use super::{Global, Namespace};
use crate::argparse::Got;

pub(super) enum Command<'a> {
    Enable {
        thread: Option<&'a str>,
        hours: Option<f64>,
    },
    Disable(Option<&'a str>),
    Status,
    Pending {
        all: bool,
        json: bool,
    },
    Cancel(&'a str),
    Logs(i64),
    Run {
        once: bool,
        poll: Option<i128>,
    },
    Stop,
    Install {
        previous: Option<&'a str>,
        startup: bool,
    },
    Uninstall {
        purge: bool,
        keep_logs: bool,
    },
    Doctor,
    Compat {
        import: Option<&'a str>,
        live: bool,
        json: bool,
    },
    Activate(&'a str),
    Diagnostics(Option<&'a str>),
    Downgrade {
        target: i64,
        stop: bool,
    },
    Unknown,
}

impl<'a> Command<'a> {
    pub(super) fn read(args: &'a Namespace) -> (Global<'a>, Self) {
        let text = |key: &str| args.get(key).text();
        let flag = |key: &str| args.get(key).on();
        let number = |key: &str| args.get(key).int();
        let global = Global {
            home: text("home"),
            codex_exe: text("codex_exe"),
            codex_home: text("codex_home"),
            quiet: flag("quiet"),
            command: text("command").unwrap_or_default(),
        };
        let command = match global.command {
            "enable" => Self::Enable {
                thread: text("thread_id"),
                hours: match args.get("lookback_hours") {
                    Got::Float(hours) => Some(*hours),
                    _ => None,
                },
            },
            "disable" => Self::Disable(text("thread_id")),
            "status" => Self::Status,
            "pending" => Self::Pending {
                all: flag("all"),
                json: flag("json"),
            },
            "cancel" => Self::Cancel(text("thread_id").unwrap_or_default()),
            "logs" => {
                let count = number("lines").unwrap_or(0);
                Self::Logs(i64::try_from(count).unwrap_or(if count < 0 {
                    i64::MIN
                } else {
                    i64::MAX
                }))
            }
            "run" => Self::Run {
                once: flag("once"),
                poll: number("poll"),
            },
            "stop" => Self::Stop,
            "install" => Self::Install {
                previous: text("edition_from"),
                startup: flag("startup"),
            },
            "uninstall" => {
                let purge = flag("purge");
                Self::Uninstall {
                    purge,
                    keep_logs: !purge || flag("keep_logs"),
                }
            }
            "doctor" => Self::Doctor,
            "compat" => Self::Compat {
                import: text("import_file"),
                live: flag("live"),
                json: flag("json"),
            },
            "activate" => Self::Activate(text("uri").unwrap_or_default()),
            "diagnostics" => Self::Diagnostics(text("out")),
            "downgrade-state" => Self::Downgrade {
                target: i64::try_from(number("to").unwrap_or(0)).unwrap_or(0),
                stop: flag("stop_watcher"),
            },
            _ => Self::Unknown,
        };
        (global, command)
    }
}
