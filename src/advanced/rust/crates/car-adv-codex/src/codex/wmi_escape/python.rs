//! The roles of the reference's own route, as the comparison harness asks them.

use super::*;

/// The reference command and both waits for the comparison harness.
pub struct HelperPlan {
    pub command: String,
    pub timeout: f64,
    pub then_sleep: f64,
}

/// `_helper_main(src_paths, workdir, pythonw, bootstrap)`, as a plan: nothing is run.
pub fn helper_plan(src_paths: &str, workdir: &str, launcher: &str, bootstrap: &str) -> HelperPlan {
    let options: Vec<String> = NO_REMOTE_DEBUG
        .iter()
        .map(|each| (*each).to_owned())
        .collect();
    HelperPlan {
        command: heartbeat_command_line(launcher, &options, bootstrap, src_paths, workdir),
        timeout: tuned().wmi_timeout,
        then_sleep: tuned().helper_seconds,
    }
}

pub fn python_helper_main(
    hands: &mut dyn RoleHands,
    src_paths: &str,
    workdir: &str,
    launcher: &str,
    bootstrap: &str,
) {
    let plan = helper_plan(src_paths, workdir, launcher, bootstrap);
    if returned(hands.create(&plan.command, plan.timeout)) {
        hands.sleep(plan.then_sleep);
    }
}

/// Which hand `_role(role, src_paths, rest)` calls on the reference's route, nothing run: `_helper_main(src_paths,
/// rest[0], rest[1], rest[2])`, `_heartbeat_main(rest[0])`, or nothing for another word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PythonRole {
    Helper,
    Heartbeat,
    Nothing,
}

/// `_role`'s dispatch on the reference's route over `rest`'s length: IndexError where the hand's words are not all there.
pub fn python_role(role: &Value, rest: usize) -> Result<PythonRole, Raised> {
    let given = |wanted: usize, found: PythonRole| {
        if rest < wanted {
            return Err(Raised(FaultKind::OutOfBounds.class()));
        }
        Ok(found)
    };
    match role {
        Value::Str(word) if word.as_str() == Some(HELPER_ROLE) => given(3, PythonRole::Helper),
        Value::Str(word) if word.as_str() == Some(HEARTBEAT_ROLE) => {
            given(1, PythonRole::Heartbeat)
        }
        _ => Ok(PythonRole::Nothing),
    }
}
