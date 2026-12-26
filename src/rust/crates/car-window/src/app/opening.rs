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

pub(super) fn initial_data(
    client: &Client,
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
    if let Ok(answer) = rx.recv_timeout(Duration::from_secs(5)) {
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
