//! `Runtime.tick` (P8), `Runtime.resident` (P22), `_auto_check` and `_Errands` (`runtime.py`).

use std::sync::Weak;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use car_adv_policy::cloud::ID as CLOUD;
use car_machine::json::Value;
use car_policy::plug::hands::ERRAND_GUARDS;
use car_policy::plug::{
    Answer, Errand, Guards, HookFailed, Point, ResidentQuestion, TickQuestion, View,
};

use super::{HookResult, Runtime, Shared, Swept, tended};
use crate::capabilities::Raised;
use crate::vocabulary::{ArmingState, JournalCode, OffReason, TRIPWIRES};
use car_adv_machine::raised::RuntimeResult;

/// A message to Codex Cloud asks for one before its claim and for one as it leaves.
const CLOUD_GUARDS: usize = 2;

/// `_Errands`: the errands of every capability on at P8 (or P22), joined; core runs this once, last in the tick, and
/// each errand runs in the registry's order. One that raises (or panics, D15) trips its own capability alone; one that
/// asks for a tripwire has its capability turned off, or, kept on, noted (K7, K8).
pub struct Errands {
    runtime: Weak<Shared>,
    errands: Vec<(String, Box<dyn Errand>)>,
}

impl Errands {
    /// **Test seam** (seat proxy5b4): `_Errands.errands`' capabilities, in the order their errands run.
    pub fn capabilities(&self) -> Vec<String> {
        self.errands
            .iter()
            .map(|(capability, _)| capability.clone())
            .collect()
    }
}

impl Errand for Errands {
    fn run(&self, view: &dyn View, guards: &mut Guards<'_>) -> Result<Value, HookFailed> {
        let asked = AtomicUsize::new(0);
        let guards: &mut Guards<'_> = &mut |body| {
            asked.fetch_add(1, Relaxed);
            guards(body)
        };
        for (capability, errand) in &self.errands {
            // A claim whose message core has no guard left for would be used up: until the next tick it is held back.
            let short = capability == CLOUD && asked.load(Relaxed) + CLOUD_GUARDS > ERRAND_GUARDS;
            let refused: &mut Guards<'_> = &mut |body| Ok(body(false));
            let guards = if short { refused } else { &mut *guards };
            // Run outside the runtime's lock: an errand waits on Codex, and the runtime's other callers need not wait.
            let _ = crate::capabilities::errand_raised();
            let ran =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| errand.run(view, guards)));
            // what it raised, where it said (`errand_failed`): the reference's log names the errand's own class
            let raised = crate::capabilities::errand_raised();
            let Some(shared) = self.runtime.upgrade() else {
                continue;
            };
            let settled = shared.enter(|runtime| -> RuntimeResult<()> {
                let Some(definition) = runtime.registry.get(capability) else {
                    return Ok(());
                };
                let asked = match ran {
                    Ok(Ok(asked)) => asked,
                    _ => {
                        let raised = raised.unwrap_or_else(|| Raised::new("Exception"));
                        return runtime.try_tripped(definition, None, &raised);
                    }
                };
                let reason = match &asked {
                    Value::Object(map) => map.get("trip").and_then(|reason| match reason {
                        Value::Str(text) => text.as_str().and_then(OffReason::parse),
                        _ => None,
                    }),
                    _ => None,
                };
                if let Some(reason) = reason.filter(|reason| TRIPWIRES.contains(reason)) {
                    let _ = runtime.arming().try_trip(&definition.id, reason)?;
                    runtime.try_states(true, &[])?;
                }
                Ok(())
            });
            // The errands after it wait for the next tick, as after any failure of the runtime's own.
            settled.map_err(|_| HookFailed)?;
        }
        Ok(Value::Null)
    }
}

impl Runtime {
    /// `tick(view)`: P8 - every trip and reset there is to find, what every capability stands at read afresh, then the
    /// capabilities that answer once a tick, joined into the one errand core runs last (`_Errands`); a watched one's
    /// is only journalled, never run. What a run kind turned off or watched still owes is tended (`TENDED`).
    pub fn tick(&self, view: &dyn View) -> HookResult<Option<Errands>> {
        self.tick_question(view.into())
    }

    pub(crate) fn tick_question(&self, q: TickQuestion<'_>) -> HookResult<Option<Errands>> {
        let view = q.view;
        self.acted.borrow_mut().clear();
        self.pooled.borrow_mut().clear();
        self.texted.borrow_mut().clear();
        if self.registry.is_empty() {
            return Ok(None);
        }
        self.auto_check();
        self.arming().try_sweep(&Swept(view))?;
        let states = self.try_states(true, &[])?;
        let mut errands = Vec::new();
        for definition in self.registry.at(Point::Tick) {
            let state = states.state_of(&definition.id);
            if state != ArmingState::Armed && tended(&definition.id) {
                // `_own(self._code_of(definition), "tend")`. The audit's F16 (seat fixb): a `make` that raises here
                // fails this capability's tend alone, as its tend's own raise does - the reference let it out of the
                // whole tick (its line was outside the try), so one faulty make stopped P8 for every capability.
                let tend = self.call_own(definition, |code| code.tend(view).map(Ok));
                match tend {
                    // Already off or watched: the next tick asks the make again.
                    Err(_) => continue,
                    Ok(Some(Ok(Ok(Answer::Is(errand))))) => {
                        errands.push((definition.id.clone(), errand));
                        continue;
                    }
                    // Already off or watched: the next tick tends it again.
                    Ok(Some(_)) => continue,
                    Ok(None) => {}
                }
            }
            if state == ArmingState::Off {
                continue;
            }
            let answer = match self.call(definition, |code| code.tick(view)) {
                Ok(answer) => answer,
                Err(raised) => {
                    self.try_tripped(definition, None, &raised)?;
                    continue;
                }
            };
            let Answer::Is(errand) = answer else {
                continue;
            };
            if state == ArmingState::Shadow {
                self.once(
                    JournalCode::WouldHave,
                    definition,
                    Point::Tick,
                    Point::Tick.as_str(),
                    None,
                )?;
                continue;
            }
            self.once(
                JournalCode::Acted,
                definition,
                Point::Tick,
                Point::Tick.as_str(),
                None,
            )?;
            errands.push((definition.id.clone(), errand));
        }
        Ok(self.joined(errands))
    }

    pub(super) fn joined(&self, errands: Vec<(String, Box<dyn Errand>)>) -> Option<Errands> {
        if errands.is_empty() {
            return None;
        }
        Some(Errands {
            runtime: self.me.borrow().clone(),
            errands,
        })
    }

    /// `_auto_check()`: the automatic compatibility check, where one is due (`autocheck.tend`); it costs the tick
    /// nothing, whatever it does.
    fn auto_check(&self) {
        if let Some(check) = &self.auto_check {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check()));
        }
    }

    /// `resident(view)`: P22 - asked only while recovery is paused: the errands of the capabilities that declare they
    /// send nothing, joined as P8's are; a watched one's journalled, never run.
    pub fn resident(&self, view: &dyn View) -> HookResult<Option<Errands>> {
        self.resident_question(view.into())
    }

    pub(crate) fn resident_question(&self, q: ResidentQuestion<'_>) -> HookResult<Option<Errands>> {
        let view = q.view;
        if self.registry.is_empty() {
            return Ok(None);
        }
        let states = self.try_states(true, &[])?;
        let mut errands = Vec::new();
        for definition in self.registry.at(Point::Resident) {
            let state = states.state_of(&definition.id);
            if state == ArmingState::Off {
                continue;
            }
            let answer = match self.call(definition, |code| code.resident(view)) {
                Ok(answer) => answer,
                Err(raised) => {
                    self.try_tripped(definition, None, &raised)?;
                    continue;
                }
            };
            let Answer::Is(errand) = answer else {
                continue;
            };
            if state == ArmingState::Shadow {
                self.once(
                    JournalCode::WouldHave,
                    definition,
                    Point::Resident,
                    Point::Tick.as_str(),
                    None,
                )?;
                continue;
            }
            self.once(
                JournalCode::Acted,
                definition,
                Point::Resident,
                Point::Tick.as_str(),
                None,
            )?;
            errands.push((definition.id.clone(), errand));
        }
        Ok(self.joined(errands))
    }
}
