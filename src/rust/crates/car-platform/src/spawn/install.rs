//! cmd /s removes exactly the outer quotes. CRT quoting cannot express that.
use super::{Spawn, list2cmdline};
use std::{io, path::Path};

impl Spawn {
    /// The command line the child is started with: `subprocess.list2cmdline(argv)`, or, where the request asks for
    /// .NET's form ([`Spawn::with_program_quoted`]), `"<program>"` and the `list2cmdline` of the rest.
    pub fn command_line(&self) -> String {
        if let Some(line) = &self.batch_line {
            return line.clone();
        }
        if !self.program_quoted {
            return list2cmdline(&self.argv);
        }
        let Some((program, rest)) = self.argv.split_first() else {
            return String::new();
        };
        // `BuildCommandLine`: `fileName.Trim()`, quoted unless it starts and ends with a quote already.
        let program = program.trim();
        let mut line = if program.starts_with('"') && program.ends_with('"') {
            program.to_owned()
        } else {
            format!("\"{program}\"")
        };
        if !rest.is_empty() {
            line.push(' ');
            line.push_str(&list2cmdline(rest));
        }
        line
    }

    /// This one batch file is the only command accepted. No caller-supplied
    /// shell text. Delayed expansion is off even if enabled in the registry.
    pub fn install_cmd(folder: &Path, args: &[String]) -> io::Result<Self> {
        let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
        let script = folder.join("Install.cmd");
        let file = script.to_str().ok_or_else(invalid)?;
        if !script.is_absolute()
            || file.contains(['"', '\r', '\n', '%'])
            || args
                .iter()
                .any(|a| !a.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'))
        {
            return Err(invalid());
        }
        let cmd = crate::setup::system_cmd()?;
        let exe = cmd.to_str().ok_or_else(invalid)?;
        let mut line = format!(r#""{exe}" /d /s /v:off /c ""{file}""#);
        for word in args {
            line.push(' ');
            line.push_str(word)
        }
        line.push('"');
        let mut spawn = Self::new(
            [exe, "/d", "/s", "/v:off", "/c", file]
                .into_iter()
                .chain(args.iter().map(String::as_str)),
        )
        .with_cwd(folder);
        spawn.batch_line = Some(line);
        Ok(spawn)
    }
}
