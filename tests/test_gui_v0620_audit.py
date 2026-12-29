"""Opening, replacement and progress contracts of the native windows."""
from pathlib import Path
import unittest

CRATES = Path(__file__).resolve().parents[1] / "src/rust/crates"
WINDOW = CRATES / "car-window/src"


class SourceTests(unittest.TestCase):
    def test_one_shot_limits_and_shutdown(self):
        bridge = (WINDOW / "bridge.rs").read_text(encoding="utf-8")
        self.assertIn("self.once(w, 60)", bridge)
        self.assertIn("self.once(w, 180)", bridge)
        process = (WINDOW / "bridge/process.rs").read_text(encoding="utf-8").split("fn read_bridge(", 1)[1]
        self.assertLess(process.index('worker("bridge once output"'), process.index('worker("bridge once input"'))
        self.assertRegex(process, r"if stop\.flag\.load\(Ordering::Acquire\) \{\s*return Err\(Error::Closed\);")
        self.assertIn("limit.saturating_sub(start.elapsed())", process)
        self.assertIn("return Err(Error::Timeout)", process)

    def test_opening_uses_saved_bounds_or_pointer_and_takes_late_words(self):
        app = (WINDOW / "app.rs").read_text(encoding="utf-8")
        self.assertIn("placement::restore(root, &screens, &mut request, sample.is_some())", app)
        self.assertIn("screens.of(anchor.unwrap_or_else(desktop::pointer))", app)
        placement = (WINDOW / "app/placement.rs").read_text(encoding="utf-8")
        restore = placement.split("pub(super) fn restore(", 1)[1].split("\n}", 1)[0]
        # Bounds asked for are the ones used; an ordinary start opens where the last ordinary close left it.
        self.assertRegex(restore, r"if !ordinary\(request, probe\) \{\s*return \(false, request\.bounds\);")
        self.assertIn("(true, saved.map(|place| place.bounds))", restore)
        self.assertIn("initial_data(&client, Duration::from_secs(5))", app)
        self.assertIn("follow.late_words(&data)", app)
        self.assertIn("drawn_at(monitor.dpi, factor)", app)
        self.assertIn("opening(monitor.work, dpi, &request", app)
        self.assertIn("Event::Scaled(d) =>", app)
        self.assertIn("follow.monitor_scale(d, factor, fitted)", app)
        self.assertIn("follow.edits(pending)", app)

    def test_log_refresh_waits_for_the_previous_read(self):
        tools = WINDOW / "tools"
        self.assertIn("PERIOD: Duration = Duration::from_secs(5)", (tools / "log.rs").read_text(encoding="utf-8"))
        form = (tools / "form.rs").read_text(encoding="utf-8")
        self.assertLess(form.index("if self.reading.contains_key(tag)"), form.index("self.reading.insert(tag, true)"))
        self.assertIn("self.reading.remove(key)", (tools / "mod.rs").read_text(encoding="utf-8"))

    def test_installer_publishes_the_shown_percentage_and_range(self):
        installer = CRATES / "car-installer/src"
        view = (installer / "view.rs").read_text(encoding="utf-8").split("if Some(id) == self.bar {", 1)[1]
        for part in ("w.bar.shown(c) * 100.", 'n.said.help = format!("{at}%")', "n.said.value = access::Value::Range",
                     "least: 0.", "most: 100.", "edit: access::Edit::ReadOnly"):
            self.assertIn(part, view)
        self.assertIn("self.access.update(|| s.read())", (installer / "native.rs").read_text(encoding="utf-8"))
