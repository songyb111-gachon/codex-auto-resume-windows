//! Adapt the report runner's windowless process to the account runner contract.
use car_machine::json::{Str, Value};

use crate::codex::account::{Ran, Runner};
use crate::codex::authfile::Fault;

/// The product's runner: report/github's process runner (windowless, suspended, in the job), as account.switch hands
/// it its argv, environment and folder.
pub struct ProcessRunner<'a>(pub &'a dyn crate::report::github::Runner);

impl Runner for ProcessRunner<'_> {
    fn run(
        &self,
        argv: &[String],
        env: &[(String, String)],
        cwd: &str,
        timeout: f64,
    ) -> Result<Value, Ran> {
        use crate::report::github::{Call, FLAGS, RunError};
        let call = Call {
            argv: argv.to_vec(),
            env: env.to_vec(),
            cwd: cwd.to_owned(),
            stdin: None,
            timeout: timeout as u64,
            flags: FLAGS,
        };
        match self.0.run(&call) {
            Ok((code, out, err)) => Ok(Value::Array(vec![
                Value::from(code),
                Value::Str(Str::new(&out)),
                Value::Str(Str::new(&err)),
            ])),
            Err(RunError::Timeout) => Err(Ran::Timeout),
            Err(RunError::Failed(class)) => Err(Ran::Raised(Fault::new(class, "the run failed"))),
            Err(RunError::Raised(class)) => Err(Ran::Raised(Fault::new(&class, "the run raised"))),
        }
    }
}
