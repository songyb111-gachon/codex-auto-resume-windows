//! Version 1. ASCII tokens followed by the exact pick JSON when present.
//! Check length before hashing so scanning every possible cut is linear.
//! The digest detects damage. It conveys no ownership or authority.
use super::*;
use crate::records::backup::Aside;
use crate::request::Removal;
use car_machine::hash::{hex, sha256};
use std::str::{FromStr, SplitWhitespace};

fn operation(op: Operation) -> &'static str {
    use Edition::*;
    use Operation::*;
    match op {
        Install(Standard) => "install-standard",
        Install(Advanced) => "install-advanced",
        Update(Standard) => "update-standard",
        Update(Advanced) => "update-advanced",
        Repair(Standard) => "repair-standard",
        Repair(Advanced) => "repair-advanced",
        ToStandard {
            delete_accounts: false,
        } => "to-standard",
        ToStandard {
            delete_accounts: true,
        } => "to-standard-delete",
        ToAdvanced => "to-advanced",
        Remove(Removal::Keep) => "keep",
        Remove(Removal::Purge) => "purge",
    }
}
fn release(value: &Option<Release>) -> String {
    match value {
        None => "-".into(),
        Some(v) if v.version.is_empty() => format!("{} ?", v.edition),
        Some(v) => format!("{} {}", v.edition, v.version),
    }
}
fn size(n: Option<u64>) -> String {
    n.map_or_else(|| "-".into(), |v| v.to_string())
}

pub(super) fn encode(record: &Coordinator) -> Result<Vec<u8>> {
    let i = &record.intent;
    let v = &i.inventory;
    let p = &record.progress;
    let m = p.migration;
    let result = match p.result {
        None => "-",
        Some(SetupResult::Running) => "0",
        Some(SetupResult::Unconfirmed) => "2",
        Some(SetupResult::LeftStopped) => "4",
        Some(SetupResult::StartedAgain) => "5",
    };
    let child = p
        .child
        .map_or_else(|| "-".into(), |c| format!("{} {}", c.pid, c.created));
    let mut body = format!(
        concat!(
            "{} {} {} {} {} {} {} {} {:?} {} {} {} {}\n",
            "{} {} {} {} {} {} {} {}\n",
            "{:?} {:?} {} {}\n",
            "{} {} {} {} {} {} {} {} {}\n",
            "{} {} {} {}\n"
        ),
        i.transaction,
        i.home,
        i.user,
        i.created,
        i.request,
        operation(i.operation),
        release(&i.source),
        release(&i.target),
        i.desktop,
        i.skip_startup,
        i.answered,
        i.running,
        i.stamp.digits(),
        v.app,
        v.runtime,
        v.settings,
        v.uninstall_folder,
        size(v.dashboard),
        size(v.icon),
        size(v.uninstaller),
        v.asides.len(),
        p.phase,
        p.checkpoint,
        child,
        result,
        p.stop_requested,
        p.owed_start,
        p.conversion_possible,
        p.registration_due,
        p.deletion_due,
        p.cleanup_due,
        p.pending,
        p.tagged,
        p.removing,
        size(m.dashboard),
        size(m.icon),
        size(m.uninstaller),
        m.settings
    );
    for aside in &v.asides {
        body.push_str(&aside.name());
        body.push('\n');
    }
    if let Some(r) = &p.removal {
        body.push_str(&format!(
            "removal {} {} {} {} {}\n",
            r.root,
            r.members.join(" "),
            r.marked[0],
            r.marked[1],
            r.marked[2]
        ));
    }
    if let Some(e) = &p.evidence {
        body.push_str(&format!(
            "proof {} {} {} {} {} {:?} {} {} {} {} {} {} {} {} {} {}\n",
            e.trees[0],
            e.trees[1],
            e.roots[0],
            e.roots[1],
            e.roots[2],
            e.rollback,
            e.legacy,
            e.keep,
            e.finishing,
            e.accounts,
            e.staged,
            e.fresh,
            e.returning,
            e.root,
            e.manifests[0],
            e.manifests[1]
        ));
    }
    let mut body = body.into_bytes();
    body.push(b'\n');
    if let Some(pick) = &p.pick {
        body.extend(pick.bytes()?);
    }
    let mut bytes = format!("CAR 1 {} {}\n", body.len(), hex(&sha256(&body))).into_bytes();
    bytes.extend(body);
    if bytes.len() > LIMIT as usize {
        return Err(Fault::Damaged);
    }
    Ok(bytes)
}

struct Fields<'a>(SplitWhitespace<'a>);
impl<'a> Fields<'a> {
    fn word(&mut self) -> Result<&'a str> {
        self.0.next().ok_or(Fault::Damaged)
    }
    fn value<T: FromStr>(&mut self) -> Result<T> {
        self.word()?.parse().map_err(|_| Fault::Damaged)
    }
    fn size(&mut self) -> Result<Option<u64>> {
        match self.word()? {
            "-" => Ok(None),
            s => s.parse().map(Some).map_err(|_| Fault::Damaged),
        }
    }
    fn release(&mut self) -> Result<Option<Release>> {
        let edition = match self.word()? {
            "-" => return Ok(None),
            "standard" => Edition::Standard,
            "advanced" => Edition::Advanced,
            _ => return Err(Fault::Damaged),
        };
        Ok(Some(Release {
            edition,
            version: match self.word()? {
                "?" => String::new(),
                word => word.into(),
            },
        }))
    }
    fn operation(&mut self) -> Result<Operation> {
        use Edition::*;
        use Operation::*;
        let word = self.word()?;
        [
            Install(Standard),
            Install(Advanced),
            Repair(Standard),
            Repair(Advanced),
            Update(Standard),
            Update(Advanced),
            ToAdvanced,
            ToStandard {
                delete_accounts: false,
            },
            ToStandard {
                delete_accounts: true,
            },
            Remove(Removal::Keep),
            Remove(Removal::Purge),
        ]
        .into_iter()
        .find(|&v| operation(v) == word)
        .ok_or(Fault::Damaged)
    }
}

pub(super) fn decode(bytes: &[u8]) -> Result<Coordinator> {
    if bytes.len() > LIMIT as usize {
        return Err(Fault::Damaged);
    }
    let end = bytes
        .iter()
        .take(100)
        .position(|&b| b == b'\n')
        .ok_or(Fault::Damaged)?;
    let header = std::str::from_utf8(&bytes[..end]).map_err(|_| Fault::Damaged)?;
    let mut h = Fields(header.split_whitespace());
    if h.word()? != "CAR" {
        return Err(Fault::Damaged);
    }
    match h.value::<u64>()? {
        0 => return Err(Fault::Damaged),
        1 => {}
        v => return Err(Fault::Newer(v)),
    }
    let body = &bytes[end + 1..];
    if h.value::<usize>()? != body.len() || h.word()? != hex(&sha256(body)) {
        return Err(Fault::Damaged);
    }
    let data = std::str::from_utf8(body).map_err(|_| Fault::Damaged)?;
    let (fields, pick) = data.split_once("\n\n").ok_or(Fault::Damaged)?;
    let mut f = Fields(fields.split_whitespace());
    let mut intent = Intent {
        transaction: f.value()?,
        home: f.word()?.into(),
        user: f.value()?,
        created: f.value()?,
        request: f.value()?,
        operation: f.operation()?,
        source: f.release()?,
        target: f.release()?,
        desktop: match f.word()? {
            "Preserve" => Desktop::Preserve,
            "Make" => Desktop::Make,
            "Remove" => Desktop::Remove,
            _ => return Err(Fault::Damaged),
        },
        skip_startup: f.value()?,
        answered: f.value()?,
        running: f.value()?,
        stamp: Stamp::parse(f.word()?)?,
        inventory: Inventory {
            app: f.value()?,
            runtime: f.value()?,
            settings: f.value()?,
            uninstall_folder: f.value()?,
            dashboard: f.size()?,
            icon: f.size()?,
            uninstaller: f.size()?,
            asides: vec![],
        },
    };
    let count = f.value::<usize>()?;
    if count > 4096 {
        return Err(Fault::Damaged);
    }
    let phase = f.word()?;
    let phase = intent
        .plan()
        .0
        .iter()
        .map(|t| t.phase)
        .find(|v| format!("{v:?}") == phase)
        .ok_or(Fault::Damaged)?;
    let mut progress = Progress {
        evidence: None,
        removal: None,
        phase,
        checkpoint: match f.word()? {
            "Intent" => Checkpoint::Intent,
            "Completed" => Checkpoint::Completed,
            _ => return Err(Fault::Damaged),
        },
        child: match f.word()? {
            "-" => None,
            v => Some(Child {
                pid: v.parse().map_err(|_| Fault::Damaged)?,
                created: f.value()?,
            }),
        },
        result: match f.word()? {
            "-" => None,
            v => Some(
                SetupResult::try_from(v.parse::<i32>().map_err(|_| Fault::Damaged)?)
                    .map_err(|_| Fault::Damaged)?,
            ),
        },
        stop_requested: f.value()?,
        owed_start: f.value()?,
        conversion_possible: f.value()?,
        registration_due: f.value()?,
        deletion_due: f.value()?,
        cleanup_due: f.value()?,
        pending: f.value()?,
        tagged: f.value()?,
        removing: f.value()?,
        migration: Migration {
            dashboard: f.size()?,
            icon: f.size()?,
            uninstaller: f.size()?,
            settings: f.value()?,
        },
        pick: if pick.is_empty() {
            None
        } else {
            Some(Pick::read(pick.as_bytes())?)
        },
    };
    for _ in 0..count {
        intent
            .inventory
            .asides
            .push(Aside::parse(f.word()?).ok_or(Fault::Damaged)?);
    }
    if let Some(tag) = f.0.next() {
        if tag == "removal" {
            let root = f.value()?;
            let mut members = std::array::from_fn(|_| String::new());
            for item in &mut members {
                *item = f.value()?;
            }
            progress.removal = Some(super::RemovalProof {
                root,
                members,
                marked: [f.value()?, f.value()?, f.value()?],
            });
        } else {
            if tag != "proof" {
                return Err(Fault::Damaged);
            }
            progress.evidence = Some(Snapshot {
                trees: [f.value()?, f.value()?],
                roots: [f.value()?, f.value()?, f.value()?],
                rollback: match f.word()? {
                    "Forward" => Undo::Forward,
                    "Reversing" => Undo::Reversing,
                    "Registering" => Undo::Registering,
                    "Registered" => Undo::Registered,
                    "Unconfirmed" => Undo::Unconfirmed,
                    "Kept" => Undo::Kept,
                    _ => return Err(Fault::Damaged),
                },
                legacy: f.value()?,
                keep: f.value()?,
                finishing: f.value()?,
                accounts: f.value()?,
                staged: f.value()?,
                fresh: f.value()?,
                returning: f.value()?,
                root: f.value()?,
                manifests: [f.value()?, f.value()?],
            });
        }
    }
    let record = Coordinator { intent, progress };
    if record.bytes()? != bytes {
        return Err(Fault::Damaged);
    }
    Ok(record)
}
