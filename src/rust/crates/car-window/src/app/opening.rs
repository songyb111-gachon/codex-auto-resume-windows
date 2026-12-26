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

/// Where the window opens, `row` pixels wide at least for its tabs (app/tabs.rs), on a screen with the room for them.
pub(super) fn opening(work: Pixels, dpi: Dpi, request: &Request, row: i32) -> Pixels {
    let wide = |v| dpi.pixels(v).max(row).min(work.w);
    let min = (wide(800.), dpi.pixels(420.).min(work.h));
    if let Some(at) = request.bounds {
        return reopen::place(at, work, min, request.frame);
    }
    let size = (wide(1000.), dpi.pixels(618.).min(work.h));
    let (x, y) = screen::centred(work, size, work);
    Pixels::new(x, y, size.0, size.1)
}

pub(super) fn setter(drawing: &Drawing, locale: &str, flow: Flow) -> Typesetter {
    let reading = if flow == Flow::RightToLeft {
        Reading::RightToLeft
    } else {
        Reading::LeftToRight
    };
    Typesetter::new(drawing, locale, reading)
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

pub fn run(args: &[String], plug: &dyn WindowPlug) -> i32 {
    faults::watch();
    faults::guard(|| begin(args, plug)).unwrap_or(1)
}

fn begin(args: &[String], plug: &dyn WindowPlug) -> i32 {
    let exe = std::env::current_exe();
    let root = exe.as_deref().ok().and_then(Path::parent);
    if let Some(root) = root.filter(|root| start::core(root).is_file()) {
        faults::follow(root);
    }
    // Every window of this program, the setup window's too, is one button in the taskbar.
    desktop::identify("CodexAutoResume.Settings");
    let request = match start::first(
        args,
        |a, r| plug.argument(a, r),
        |named| match named {
            Some((path, parent)) => car_installer::remove::run(path, parent),
            None => car_installer::remove::refused(),
        },
        car_installer::handover::run,
    ) {
        Ok(request) => request,
        Err(code) => return code,
    };
    let (Ok(exe), Some(root)) = (&exe, root) else {
        return 1;
    };
    let _aware = PerMonitor::enter();
    if let Some(ask) = start::hand_over(args, &request, false)
        && start::ask_peer(exe, &ask)
    {
        return 0;
    }
    let view = start::outside(args, false, start::host, desktop::outside);
    if view == View::Relaunched {
        return 0;
    }
    if !start::core(root).is_file() {
        desktop::error(
            TITLE,
            &format!(
                "Codex Auto Resume is not installed in this location.\r\n\r\n{}",
                root.display()
            ),
        );
        return 1;
    }
    match open(root, request, plug, view, None) {
        Ok(code) => code,
        Err(e) => {
            faults::fault(e);
            1
        }
    }
}

/// What everything is drawn at: the monitor's own scale times the reader's text size.
pub(super) fn drawn_at(monitor: Dpi, text: f32) -> Dpi {
    Dpi::new((monitor.dots() as f32 * text).round() as u32)
}

pub(super) fn initial_data(
    client: &Client,
    wait: Duration,
) -> Drawn<(Data, Drawing, String, mpsc::Receiver<Answer>)> {
    let mut data = Data::new();
    data.now = seconds();
    let (tx, rx) = mpsc::channel();
    if let Some((_, call)) = data.drain().pop() {
        let _ = client.ask(call, move |result| {
            let _ = tx.send(result);
        });
    }
    let drawing = Drawing::new()?;
    if let Ok(answer) = rx.recv_timeout(wait) {
        data.complete(Read::Strings, answer, 0)
    }
    let locale = data
        .words
        .as_ref()
        .and_then(|w| w.language.as_str())
        .unwrap_or("en")
        .to_owned();
    Ok((data, drawing, locale, rx))
}

#[cfg(test)]
mod tests {
    //! tests/test_gui_v0620_audit.py.
    use super::*;
    use crate::bridge::{Call, Error, Lines, Transport};
    use std::sync::{Arc, atomic::AtomicBool};

    /// A helper that takes every request and answers none until it is told to.
    struct Silent {
        lines: Option<Lines>,
        held: mpsc::Sender<(Lines, String)>,
    }
    impl Transport for Silent {
        fn open(&mut self, lines: Lines) -> Result<(), Error> {
            self.lines = Some(lines);
            Ok(())
        }
        fn write(&mut self, line: String) -> Result<(), Error> {
            let lines = self.lines.take().ok_or(Error::Lost)?;
            self.held.send((lines, line)).map_err(|_| Error::Lost)
        }
        fn close(&mut self, _: bool) {}
        fn once(
            &mut self,
            _: Call,
            _: Duration,
            _: Arc<AtomicBool>,
            done: Box<dyn FnOnce(Answer) + Send>,
        ) {
            done(Err(Error::Lost))
        }
    }
    #[test]
    fn a_window_whose_words_do_not_come_opens_in_english_and_takes_them_later() {
        let (held, asked) = mpsc::channel();
        let client = Client::start(Silent { lines: None, held }).unwrap();
        let start = Instant::now();
        let wait = Duration::from_millis(200);
        let (data, _, locale, rx) = initial_data(&client, wait).unwrap();
        assert!(start.elapsed() >= wait && start.elapsed() < Duration::from_secs(30));
        assert_eq!(locale, "en");
        assert!(data.words.is_none() && rx.try_recv().is_err());
        assert_eq!(
            data.word("en", "action.save"),
            crate::hero::word("en", "action.save")
        );
        // The answer is still waited for: what comes late reaches the window's loop.
        let (lines, request) = asked.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(request.contains("strings"));
        let request = car_machine::json::from_str(&request).unwrap();
        let id = crate::display::number(&request.into_object().unwrap(), "id");
        lines.post(Ok(format!(r#"{{"id":{id},"reply":{{"ok":true}}}}"#)));
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().is_ok());
    }

    #[test]
    fn it_opens_where_it_was_or_in_the_middle_of_the_pointers_monitor() {
        let work = Pixels::new(1920, 40, 1600, 860);
        let ask = |bounds| Request {
            bounds,
            ..Request::default()
        };
        let at = opening(work, Dpi::PLAIN, &ask(None), 0);
        assert_eq!((at.w, at.h), (1000, 618));
        assert!((2 * at.x + at.w - (2 * work.x + work.w)).abs() <= 1);
        assert!((2 * at.y + at.h - (2 * work.y + work.h)).abs() <= 1);
        let was = Pixels::new(1990, 90, 1100, 700);
        assert_eq!(opening(work, Dpi::PLAIN, &ask(Some(was)), 0), was);
    }

    #[test]
    fn it_is_drawn_at_its_monitors_scale_times_the_text_size() {
        let work = Pixels::new(0, 0, 7680, 4320);
        let dpi = drawn_at(Dpi::new(192), 1.5);
        assert_eq!(dpi.scale(), 3.);
        let at = opening(work, dpi, &Request::default(), 0);
        assert_eq!((at.w, at.h), (3000, 1854));
        // No smaller than its least at that scale, whatever it is asked for.
        let small = Request {
            bounds: Some(Pixels::new(10, 10, 100, 100)),
            ..Request::default()
        };
        let at = opening(work, dpi, &small, 0);
        assert_eq!((at.w, at.h), (2400, 1260));
        assert_eq!(drawn_at(Dpi::new(144), 1.), Dpi::new(144));
    }
}
