//! Published reader versions and their installer protocols (install.ps1 2020-2103).
use super::*;
use crate::outcome::Rollback;
type Key = [u32; 5];
fn key(word: &str) -> Result<Key> {
    fn number(s: &str) -> Result<u32> {
        require((1..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()))?;
        s.parse().map_err(|_| Fault::Damaged.into())
    }
    let (main, stage) = word
        .split_once('-')
        .map_or((word, None), |(v, s)| (v, Some(s)));
    let mut fields = main.split('.');
    let mut next = || number(fields.next().unwrap_or_default());
    let mut parts = [next()?, next()?, next()?, 2, 0];
    require(fields.next().is_none())?;
    if let Some(stage) = stage {
        let (channel, n) = match stage.split_once('.') {
            Some((name, digits)) => {
                let n = number(digits)?;
                require((2..=999).contains(&n) && !digits.starts_with('0'))?;
                (name, n)
            }
            None => (stage, 1),
        };
        parts[3] = match channel {
            "alpha" => 0,
            "beta" => 1,
            _ => return Err(Fault::Damaged.into()),
        };
        parts[4] = n;
    }
    Ok(parts)
}

pub(super) fn schema(version: &str) -> Result<u8> {
    let v = key(version)?;
    for (since, form) in [
        ("0.6.16-beta", 5),
        ("0.6.15", 4),
        ("0.6.15-beta", 5),
        ("0.6.11-beta", 4),
        ("0.6.0", 3),
    ] {
        if v >= key(since)? {
            return Ok(form);
        }
    }
    Ok(2)
}
/// `version` is `least` or a later one. A version that cannot be read is no version that is known to be.
fn since(version: &str, least: &str) -> bool {
    matches!((key(version), key(least)), (Ok(there), Ok(least)) if there >= least)
}
pub(super) fn reads_settings(version: &str) -> bool {
    // All versions with the compatibility mark read form 7 or newer.
    since(version, "0.6.17")
}

pub(super) fn register(
    site: &Installation<'_>,
    version: &str,
    running: bool,
    skip: bool,
    worker: &mut dyn Worker,
    out: &mut dyn Output,
) -> Result<i32> {
    let role = Role::Setup {
        keep: windows::keep_state(version),
        skip_startup: skip,
        stopped: !running && since(version, "0.6.16"),
        from: None,
    };
    let code = worker.run(Source::Installed(site.proof), role, out)?;
    #[cfg(test)]
    crate::points::at("old setup", "exit")?;
    if !matches!(code, 0 | 2) {
        say(out, M::RegistrationFailed);
        if running {
            say(out, M::OldWatcherStopped);
        }
        say(out, M::InstallOldAgain);
        return Err(failed(out, F::Rollback(Rollback::Unregistered)));
    }
    let code = if running
        && worker.run(Source::Installed(site.proof), Role::WatcherRunning, out) != Ok(0)
    {
        2
    } else {
        code
    };
    say(out, M::RegisteredAgain);
    if running {
        if code == 0 {
            say(out, M::StartedAgain);
        } else {
            say(out, M::RestartUnconfirmed);
            say(out, M::StartAtSignIn);
        }
    }
    Ok(code)
}

#[derive(Default)]
struct Conversion {
    line: Option<String>,
    duplicate: bool,
}
impl Output for Conversion {
    fn emit(&mut self, event: Event) -> Answer<()> {
        if let Event::Line(line) = event
            && line.stream == crate::output::Stream::Out
            && let Some(text) = line.text.trim_start().strip_prefix("downgrade: ")
        {
            self.duplicate |= self
                .line
                .replace(text.chars().take(100).collect())
                .is_some()
                || text.len() > 100;
        }
        Ok(())
    }
}
impl Conversion {
    fn success(&self) -> bool {
        if self.duplicate {
            return false;
        }
        match self.line.as_deref() {
            Some("nothing") => true,
            Some(text) => {
                let fields: Vec<_> = text.split(' ').collect();
                fields.len() == 6
                    && fields[0] == "converted"
                    && matches!(fields[5], "0" | "1")
                    && fields[1..5].iter().all(|n| {
                        (1..=9).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())
                    })
            }
            _ => false,
        }
    }
}

impl Run<'_> {
    pub(super) fn convert(&self, worker: &mut dyn Worker, out: &mut dyn Output) -> Result<bool> {
        let name = Path::new(STATE);
        match self.home.inspect(name)? {
            None | Some(Kind::File(0)) => return Ok(true),
            Some(Kind::File(_)) => {}
            _ => return Err(Fault::Damaged.into()),
        }
        let version = &self.intent().source.as_ref().ok_or(Fault::Damaged)?.version;
        let target = match schema(version) {
            Ok(form) => form,
            // Without its number the version is still told by its layout: every one with a core reads this form. What an
            // older one reads is not known, so the new version stays.
            Err(_) if !self.legacy => 5,
            Err(_) => return Ok(false),
        };
        let form = || -> Result<u8> {
            let (bytes, size) = Records::prefix(self.home, name)?;
            Ok(records::state::Header::read(&bytes, size, false)?.form)
        };
        if form()? <= target {
            return Ok(true);
        }
        // Where the installed core has gone the archive's own converts the state.
        let whole = self.whole()?;
        let source = if whole {
            Source::Installed(self.site.proof)
        } else {
            Source::Archive
        };
        let mut capture = Conversion::default();
        let result = worker.run(source, Role::Convert { schema: target }, &mut capture);
        if result != Ok(0) || !capture.success() || form()? > target {
            let held = result == Ok(3) && capture.line.as_deref() == Some("watcher-running");
            say(
                out,
                if held {
                    M::ConversionHeld
                } else {
                    M::ConversionFailed
                },
            );
            say(out, M::OldReaderRefuses);
            say(out, M::KeepNewState);
            return if whole {
                Ok(false)
            } else {
                Err(Unreadable::Changed.into())
            };
        }
        say(out, M::Converted(crate::output::Version(version)));
        Ok(true)
    }
}

#[cfg(test)]
#[path = "../../../tests/support/reader.rs"]
mod tests;
