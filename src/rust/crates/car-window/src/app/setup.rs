//! The setup window over this one, while an update or another version installs. This window stays its owner, held, and
//! goes on being drawn; the setup window has the keyboard, and only its run's end or the person closes it.
use super::*;
use crate::page::{Ended, Installation, Key, ResultOf};
use car_installer::{
    Words,
    live::{Live, Over},
    window::Window as Installer,
};

#[derive(Default)]
pub(super) struct Host {
    live: Option<(Key, Key, Live)>,
    taken: bool,
}
impl Host {
    pub fn active(&self) -> bool {
        self.live.is_some()
    }
    /// One pass: a run a page asked for is shown, the one that is up goes on, and its page hears how it ended.
    pub fn step(
        &mut self,
        owner: &Rc<Window>,
        surface: &mut Surface<'_>,
        clock: &Clock,
        text: f32,
        data: &Data,
    ) -> Drawn<()> {
        if self.live.is_none()
            && owner.enabled()
            && let Some((page, key, setup)) = surface.book.setup.take()
        {
            restored(owner);
            let window = Installer::new(setup.flow, Words::new(surface.locale));
            let over = Over {
                window: owner,
                theme: surface.skin.theme().clone(),
                motion: clock.motion(),
                text,
            };
            let work = setup.work;
            let live = Live::open(window, Some(&over), move |_, updates| work(updates));
            match live {
                Ok(Some(live)) => self.live = Some((page, key, live)),
                _ => return self.tell(page, key, ResultOf::Unavailable, surface, data),
            }
        }
        let Some((page, key, live)) = &mut self.live else {
            return Ok(());
        };
        if std::mem::take(&mut surface.book.dismissed) && live.ended() {
            self.taken = true;
            live.dismiss()
        }
        let (page, key) = (*page, *key);
        match live.turn() {
            Ok(None) => {
                surface.book.shown = if live.ended() {
                    Installation::Finished
                } else {
                    Installation::Running
                };
                Ok(())
            }
            Ok(Some(end)) => {
                let ended = Ended {
                    code: end.code,
                    dashboard: end.dashboard,
                    log: end.log,
                    taken: std::mem::take(&mut self.taken),
                };
                self.live = None;
                restored(owner);
                self.tell(page, key, ResultOf::Setup(ended), surface, data)
            }
            // Nothing to show it with any more. The run goes on, as when the window closes before it.
            Err(_) => {
                self.live = None;
                restored(owner);
                self.tell(page, key, ResultOf::Setup(Ended::default()), surface, data)
            }
        }
    }
    fn tell(
        &mut self,
        page: Key,
        key: Key,
        answer: ResultOf,
        surface: &mut Surface<'_>,
        data: &Data,
    ) -> Drawn<()> {
        surface.book.shown = Installation::Idle;
        let answer = Message::Answered(key, answer);
        surface.book.deliver(page, answer, data);
        Ok(())
    }
}
/// Show desktop minimises this window under the setup window: it comes back for it, and once that has closed.
fn restored(owner: &Window) {
    if owner.stance() == Stance::Minimised {
        owner.show(Show::Restored)
    }
}
