//! Placement and input at the owner boundary.
use super::*;
#[derive(Default)]
pub(super) struct Mail(pub(super) VecDeque<Event>);
impl Receiver for Mail {
    fn event(&mut self, _: Id, event: Event) {
        self.0.push_back(event)
    }
}

pub(super) fn stamp(root: &Path) -> u64 {
    let Ok(m) = root.join("config/settings.json").metadata() else {
        return 0;
    };
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| {
            (d.as_nanos() as u64 / 100)
                .wrapping_mul(31)
                .wrapping_add(m.len())
        })
}

pub(super) fn opening(work: Pixels, dpi: Dpi, request: &Request) -> Pixels {
    let min = (dpi.pixels(800.).min(work.w), dpi.pixels(420.).min(work.h));
    if let Some(at) = request.bounds {
        return reopen::place(at, work, min, request.frame);
    }
    let size = (dpi.pixels(1000.).min(work.w), dpi.pixels(618.).min(work.h));
    let (x, y) = screen::centred(work, size, work);
    Pixels::new(x, y, size.0, size.1)
}

pub(super) fn seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
pub(super) fn heading(locale: &str, data: &Data, plug: &dyn WindowPlug) -> Hero {
    let mut h = Hero::read(locale, data, seconds());
    plug.hero(&mut h);
    h
}

/// ReleaseCapture synchronously tells this same owner that it lost capture.
/// Suppress only the acknowledgement of our own release. A real transfer
/// still cancels the gesture and dismisses any active menu.
pub(super) fn capture(w: &Window, mail: &RefCell<Mail>, on: bool) {
    let before = mail.borrow().0.len();
    w.capture(on);
    if !on {
        let mut mail = mail.borrow_mut();
        if let Some(i) = mail
            .0
            .iter()
            .skip(before)
            .position(|e| matches!(e, Event::Uncaptured))
        {
            mail.0.remove(before + i);
        }
    }
}
