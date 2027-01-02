//! What stands now, asked before every question to GitHub, and the questions a check asks.

use super::*;

impl Flow {
    /// `standing(runtime, definition, sending=)`: why nothing of the kind may be done now, or None: a policy, off, or - to
    /// check or send - watched. A policy is looked at first, since under one a capability reads as off.
    pub fn standing(
        &self,
        runtime: &Arc<dyn Runtime>,
        definition: &CapabilityDef,
        sending: bool,
    ) -> Result<Option<String>, String> {
        let policy = runtime.policy()?;
        if policy.forbid {
            return Ok(Some(Refusal::ForbiddenByPolicy.as_str().to_owned()));
        }
        if !policy.admits(&definition.id) {
            return Ok(Some(Refusal::NotAllowedByPolicy.as_str().to_owned()));
        }
        let state = runtime
            .state_of(&definition.id)?
            .unwrap_or(ArmingState::Off);
        if state == ArmingState::Off {
            return Ok(Some(ReportRefusal::NotOn.as_str().to_owned()));
        }
        if sending && state != ArmingState::Armed {
            let stored = runtime.stored_state(&definition.id).unwrap_or(None);
            return Ok(Some(
                if policy.force_shadow && stored == Some(ArmingState::Armed) {
                    Refusal::ShadowForcedByPolicy.as_str()
                } else {
                    ReportRefusal::Watched.as_str()
                }
                .to_owned(),
            ));
        }
        Ok(None)
    }

    pub fn pause(&self) -> Option<String> {
        reading::pause_reason(reading::paused(&self.paths)).map(|reason| reason.as_str().to_owned())
    }

    /// Why GitHub is asked nothing more: the capability is not on now, as a send needs it, or all is paused.
    pub(super) fn stopped(
        &self,
        runtime: &Arc<dyn Runtime>,
        definition: &CapabilityDef,
    ) -> Result<(), GhError> {
        let why = self.standing(runtime, definition, true);
        match why.map_err(GhError::Raised)?.or_else(|| self.pause()) {
            Some(why) => Err(GhError::Stopped(why)),
            None => Ok(()),
        }
    }

    fn gh(&self) -> Option<String> {
        if let Some(find) = &self.config.find {
            return find();
        }
        let mut places = vec![self.paths.home.clone()];
        places.extend(self.config.unsafe_extra.iter().cloned());
        let cwd = std::env::current_dir()
            .map(|found| found.to_string_lossy().into_owned())
            .unwrap_or_default();
        github::find_gh(&*self.config.os, None, &places, &cwd)
    }

    /// What sending `build` would do, or the status to end with. Being admitted preceded the wait for the home's mutex,
    /// and the person may turn the capability off at any moment: asked again before each question.
    pub(super) fn inspect(
        &self,
        runtime: &Arc<dyn Runtime>,
        definition: &CapabilityDef,
        build: &Build,
    ) -> Result<Inspected, Done> {
        let stop = || self.stopped(runtime, definition);
        let found = stop().and_then(|()| {
            github::inspect(
                build.raw.as_bytes(),
                &build.document,
                &build.login,
                self.gh().as_deref(),
                &self.paths.advanced_dir,
                &reading::Guard {
                    runner: &*self.config.runner,
                    stop: &stop,
                },
            )
        });
        found.map_err(|why| match why.code() {
            Some(code) => Ok(self.refused(runtime, definition, &code)),
            None => Err(gh_class(why)),
        })
    }
}
