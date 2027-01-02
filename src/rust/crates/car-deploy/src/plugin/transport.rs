//! Invoke-Codex. Only a selected engine can issue a request. Timeout
//! discards both streams even when termination raced with a normal exit.
use super::{Cli, MARKET};
use crate::event::{Answer, CODEX_LIMIT, PluginCommand, Unreadable, VerifiedHome};
use crate::home::unreadable;
use car_platform::deployment::codex::plugin_request;
use car_platform::spawn::{Captured, Child, Spawn, SpawnError};
use std::time::Duration;

pub trait Call {
    fn wait(&mut self, limit: Duration) -> Answer<Option<i32>>;
    fn end(&mut self);
    fn streams(&mut self) -> Answer<[Vec<u8>; 2]>;
    fn output(&mut self, _listing: bool) -> Answer<[Vec<u8>; 2]> {
        self.streams()
    }
}
pub trait Transport {
    type Running: Call;
    fn start(&mut self, request: Spawn) -> Answer<Self::Running>;
}

/// A start of an engine that holds a changeable image until the process is there and rechecks its signer: car-codex's
/// pairing::start_engine_here, or car-place's.
pub type Starts<'a> = &'a dyn Fn(&Spawn, bool) -> Result<Child, SpawnError>;
pub struct Native<'a>(pub Starts<'a>);
impl Transport for Native<'_> {
    type Running = Captured;
    fn start(&mut self, request: Spawn) -> Answer<Captured> {
        if car_platform::realworld::launch_refused(request.argv()) {
            return Err(Unreadable::Denied);
        }
        request
            .capture(|request| (self.0)(request, cfg!(test)))
            .map_err(|why| match why {
                SpawnError::Os(err) => unreadable(err),
                SpawnError::Timeout => Unreadable::TimedOut,
            })
    }
}
impl Call for Captured {
    fn wait(&mut self, limit: Duration) -> Answer<Option<i32>> {
        self.child
            .wait_timeout(limit)
            .map_err(unreadable)?
            .map(|exit| exit.code().ok_or(Unreadable::Invalid))
            .transpose()
    }
    fn end(&mut self) {
        // The original process handle, never a PID looked up after the wait.
        let _ = self.child.kill();
    }
    fn streams(&mut self) -> Answer<[Vec<u8>; 2]> {
        self.output(true)
    }
    fn output(&mut self, listing: bool) -> Answer<[Vec<u8>; 2]> {
        Captured::output(self, 16 * 1024 * 1024, listing).map_err(unreadable)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    Late,
    Exit { code: i32, out: String, err: String },
}
impl Reply {
    pub fn success(&self) -> bool {
        matches!(self, Self::Exit { code: 0, .. })
    }
}
fn decode(bytes: Vec<u8>) -> String {
    let raw = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    String::from_utf8_lossy(raw).into_owned()
}

impl Cli {
    pub(crate) fn invoke(
        &self,
        transport: &mut impl Transport,
        command: PluginCommand,
        target: Option<(&VerifiedHome<'_>, &str)>,
    ) -> Answer<Reply> {
        use PluginCommand::*;
        let mut args = Vec::<String>::new();
        match command {
            Support => args.push("--help".into()),
            ListPlugins => {
                args.extend(["list", "--json", "--marketplace", MARKET].map(String::from))
            }
            ListAll => args.extend(["list", "--json"].map(String::from)),
            ListMarkets => args.extend(["marketplace", "list", "--json"].map(String::from)),
            AddMarket => {
                let (home, _) = target.ok_or(Unreadable::Invalid)?;
                let app = home.home.ok_or(Unreadable::Changed)?.root().join("app");
                let app = app.to_str().ok_or(Unreadable::Invalid)?;
                args.extend(["marketplace", "add", app].map(String::from));
            }
            RemoveMarket => args.extend(["marketplace", "remove", MARKET].map(String::from)),
            Add | Remove => {
                let (_, name) = target.ok_or(Unreadable::Invalid)?;
                args.push(if command == Add { "add" } else { "remove" }.into());
                args.push(format!("{name}@{MARKET}"));
            }
        }
        let mut call = transport.start(plugin_request(&self.0, args))?;
        let Some(code) = call.wait(CODEX_LIMIT)? else {
            call.end();
            let _ = call.wait(Duration::from_secs(10));
            return Ok(Reply::Late);
        };
        let [out, err] =
            call.output(code == 0 && matches!(command, ListPlugins | ListAll | ListMarkets))?;
        Ok(Reply::Exit {
            code,
            out: decode(out),
            err: decode(err),
        })
    }
}
