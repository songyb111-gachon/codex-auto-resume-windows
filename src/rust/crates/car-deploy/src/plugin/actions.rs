//! Installation may repoint on a specific conflict. Removal has no such
//! exception. Both routes ask again before trusting a local source.
use super::{
    Check, Cli, Core, Discovery, Engines, MARKET, Source,
    transport::{Reply, Transport},
};
use crate::event::{Answer, CODEX_LIMIT, Event, Output, PluginCommand as Cmd, VerifiedHome};
use crate::home::{canonical, inside};
use crate::outcome::Failure;
use crate::output::{Location, Message as M, Name, Progress, Step};
use crate::request::Edition;
use std::path::Path;

fn say(out: &mut dyn Output, m: M<'_>) {
    let _ = out.emit(Event::Line(m.line()));
}

pub enum Support {
    Refused(Failure<'static>),
    Deferred,
    Skip,
    Ready(Cli),
}
impl Discovery {
    /// Before claiming the home. The help call has the transaction's
    /// timeout, distinct from the outer setup program's preflight.
    pub fn support(self, io: &mut impl Transport, out: &mut dyn Output) -> Answer<Support> {
        if matches!(self, Self::Missing | Self::Unavailable(_)) {
            return Ok(Support::Refused(Failure::MissingCodex));
        }
        say(out, M::Found);
        let Self::Ready(cli) = self else {
            return Ok(Support::Deferred);
        };
        Ok(match cli.invoke(io, Cmd::Support, None)? {
            Reply::Late => Support::Skip,
            Reply::Exit { code: 0, .. } => Support::Ready(cli),
            _ => Support::Refused(Failure::Unsupported),
        })
    }
}

impl Support {
    /// Once the installed verifier exists, repeat discovery for a deferred
    /// engine. Retain only a proved engine for the later registration.
    pub fn after_copy(
        self,
        source: &impl Engines,
        out: &mut dyn Output,
    ) -> Result<Option<Cli>, Failure<'static>> {
        if let Self::Refused(f) = self {
            return Err(f);
        }
        say(out, M::Register);
        Ok(match self {
            Self::Ready(cli) => Some(cli),
            Self::Deferred => match Discovery::find(source, Check::Now(Core::Installed)) {
                Discovery::Ready(cli) => Some(cli),
                _ => {
                    say(out, M::Untrusted);
                    None
                }
            },
            Self::Skip => None,
            Self::Refused(_) => unreachable!(),
        })
    }
}

pub struct Plugin<'a> {
    pub home: &'a VerifiedHome<'a>,
    pub name: &'a str,
}

pub enum Removed {
    Finished,
    LeftRegistered,
    KeepRuntime(Failure<'static>),
}

impl Plugin<'_> {
    fn owns(&self, source: &str, exact: bool) -> bool {
        let Some(home) = self.home.home else {
            return false;
        };
        let Ok(path) = canonical(Path::new(source)) else {
            return false;
        };
        let Ok(app) = canonical(&home.root().join("app")) else {
            return false;
        };
        if exact {
            path == app
        } else {
            inside(&path, &app)
        }
    }

    /// A list timeout skips even the marketplace question. On a retryable
    /// failure the transaction emits Outcome::Failed's final line.
    pub fn remove(
        &self,
        cli: &Cli,
        io: &mut impl Transport,
        out: &mut dyn Output,
    ) -> Answer<Removed> {
        let plugin = Name(self.name);
        let market = Name(MARKET);
        let target = Some((self.home, self.name));
        say(out, M::AskPlugins);
        let failed = Removed::KeepRuntime(Failure::Plugin);
        match cli.plugin_source(io, self.name)? {
            Source::Late => {
                say(out, M::TimedOut((CODEX_LIMIT.as_secs() / 60) as u32));
                say(out, M::StillListed);
                say(out, M::ManualRemoval);
                say(out, M::ManualPlugin(plugin));
                say(out, M::ManualMarket(market));
                return Ok(Removed::LeftRegistered);
            }
            Source::Unavailable => {
                say(out, M::PluginUnreadable);
                return Ok(failed);
            }
            Source::Absent => say(out, M::NoPlugin),
            Source::Found(path) if self.owns(&path, false) => {
                say(out, M::RemovePlugin);
                if !cli.invoke(io, Cmd::Remove, target)?.success() {
                    say(out, M::PluginFailed(plugin));
                    say(out, M::Retry);
                    return Ok(failed);
                }
            }
            Source::Found(path) => {
                say(out, M::ForeignPlugin(plugin));
                say(out, M::PluginSource(Location(&path)));
            }
        }
        let failed = Removed::KeepRuntime(Failure::Market);
        match cli.marketplace(io)? {
            Source::Unavailable | Source::Late => {
                say(out, M::MarketUnreadable(market));
                say(out, M::Retry);
                return Ok(failed);
            }
            Source::Absent => say(out, M::NoMarket(market)),
            Source::Found(path) if self.owns(&path, false) => {
                say(out, M::RemoveMarket);
                if !cli.invoke(io, Cmd::RemoveMarket, target)?.success() {
                    say(out, M::MarketFailed(market));
                    say(out, M::Retry);
                    return Ok(failed);
                }
            }
            Source::Found(path) => {
                say(out, M::ForeignMarket(market));
                say(out, M::NotOwned);
                say(out, M::MarketSource(Location(&path)));
            }
        }
        Ok(Removed::Finished)
    }

    /// At the transaction's irreversible registration point. The callback
    /// is Installation::release_launchers(CacheBusy), including its pause.
    pub fn register(
        &self,
        cli: Option<&Cli>,
        io: &mut impl Transport,
        out: &mut dyn Output,
        previous: Option<Edition>,
        counts: bool,
        release: impl FnOnce(&mut dyn Output) -> Answer<bool>,
    ) -> Answer<bool> {
        let call = |io: &mut _, cmd| match cli {
            Some(engine) => engine.invoke(io, cmd, Some((self.home, self.name))),
            None => Ok(Reply::Exit {
                code: 1,
                out: String::new(),
                err: String::new(),
            }),
        };
        let mut progress = Progress::default();
        let mut count = |out: &mut dyn Output, n| {
            if let Some(line) = progress.count(counts, Step::Plugin, n, 3) {
                say(out, line);
            }
        };
        let mut added = call(io, Cmd::AddMarket)?;
        if failed_with(&added, &["already added from a different source"]) {
            say(out, M::Repoint);
            call(io, Cmd::RemoveMarket)?;
            added = call(io, Cmd::AddMarket)?;
        }
        count(out, 1);
        let local = if added.success()
            && let Some(cli) = cli
        {
            matches!(cli.marketplace(io)?,Source::Found(root) if self.owns(&root,true))
        } else {
            false
        };
        if !local {
            say(out, M::LocalFailed)
        }
        count(out, 2);
        let ok = if local {
            let mut installed = call(io, Cmd::Add)?;
            if failed_with(&installed, &["os error 5", "back up plugin cache"]) && release(out)? {
                installed = call(io, Cmd::Add)?;
            }
            installed.success()
        } else {
            false
        };
        if ok {
            say(out, M::Registered)
        } else if let Some(from) = previous {
            let label = |edition| {
                Name(match edition {
                    Edition::Standard => "Standard edition",
                    Edition::Advanced => "Advanced edition",
                })
            };
            say(out, M::OldPlugin(label(from)));
            say(out, M::Tools(label(from.other())));
            say(out, M::OldSkill);
            say(out, M::SkillRetry);
        } else {
            say(out, M::PluginStale);
            say(out, M::FinishPlugin);
        }
        count(out, 3);
        Ok(ok)
    }
}

fn failed_with(reply: &Reply, words: &[&str]) -> bool {
    let Reply::Exit { code, out, err } = reply else {
        return false;
    };
    if *code == 0 {
        return false;
    }
    let message = format!("{err}{out}").to_ascii_lowercase();
    words.iter().any(|word| message.contains(word))
}
