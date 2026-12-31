"""The window's stills drawn offscreen at a pinned 150 %, whatever display the machine has (v0.6.20).

The maintainer (2026-10-30): the pictures the same every time, whatever monitor is connected. With the 150 % monitor
unplugged, the laptop's 200 % panel drew every window still at 2000x1386 where the committed set is 1500x1041. Now the
window draws its stills itself, offscreen, at scripts/build/make_screenshots.py PINNED_DPI - and on the 200 % laptop all 23 stills
so drawn were the committed 150 % captures byte for byte. v0.6.24: no window has Windows' title bar any more (its caption
is its own), so a still is the client area alone with its corners cut, and the title bar once kept
from a capture (build/window_frame.py, build/frame/) went. These hold the pieces that make that so:

- the pin lives in the render mode only (a job's `scale`), and what it pins: the display scale, the text size, the
  screen the window opens on, a list's header;
- a still has no title bar, and nothing reads the one that was kept;
- the setup window's offscreen still is framed by the very code the window's is;
- the generator, its manifest and its staleness speak of the pinned DPI, never the display's.

A live drawing, compared with the committed pictures, runs where CAR_PINNED_STILLS=1 asks for it (it draws with this
machine's fonts and ClearType, which a CI runner does not share): the main session's proof.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest

import source_tree
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "src"), str(ROOT / "scripts" / "build"), str(ROOT / "tests")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import make_screenshots as shots  # noqa: E402

CRATES = ROOT / "src/rust/crates"
UI = CRATES / "car-ui/src"
RENDER = UI / "render_job/window.rs"
SETUP = CRATES / "car-installer/src/render_job.rs"
DRIVER = CRATES / "car-window/examples/dashboard_job/driver.rs"


def manifest() -> dict:
    return json.loads(shots.MANIFEST.read_text(encoding="utf-8"))


class PinTests(unittest.TestCase):
    def test_the_pinned_scale_is_the_one_every_committed_window_picture_has(self):
        self.assertEqual(shots.PINNED_DPI, 144)
        self.assertEqual(shots.PINNED_SCALE, 1.5)
        recorded = manifest()
        self.assertEqual(recorded.get("window_dpi", recorded.get("system_dpi")), shots.PINNED_DPI)
        self.assertIsNone(shots.stills_dpi_problem(recorded))
        self.assertIn("200", shots.stills_dpi_problem({"window_dpi": 200}) or "")
        opening = re.search(r"_ => \(1000\., (\d+)\.\)", DRIVER.read_text(encoding="utf-8"))
        self.assertEqual(int(opening.group(1)), shots.OPENING_HEIGHT, "a still's client height")

    def test_the_render_mode_alone_pins_and_only_when_the_job_names_a_scale(self):
        render = RENDER.read_text(encoding="utf-8")
        self.assertIn('let scale = job["scale"]', render)
        self.assertIn('.filter(|scale| (0.5..=8.0).contains(scale))', render)
        self.assertIn('.ok_or("the job pins no scale")?', render)
        self.assertIn("scale: grown(scale, job)", render)
        self.assertIn("scale: job.scale", render)
        self.assertIn("text: TextSize::default()", render)
        driver = DRIVER.read_text(encoding="utf-8")
        self.assertIn("height: (height * look.scale).round_ties_even() as i32", driver)
        self.assertIn("measure: measure(setter, room)", driver)
        setup = SETUP.read_text(encoding="utf-8")
        self.assertIn('self.scale = job["scale"]', setup)
        self.assertIn('.ok_or("missing scale")?', setup)
        self.assertIn("text: TextSize::default()", setup)
        for source in (render, driver, setup):
            self.assertNotRegex(source, r"system_dpi|GetDpiFor|monitor_from|desktop::")
        app = (CRATES / "car-window/src/app.rs").read_text(encoding="utf-8")
        self.assertIn("monitor.dpi.dips(at.h)", app)
        self.assertNotIn('job["scale"]', app)

    def test_the_controls_steps_in_points_follow_the_font_factor(self):
        job = (UI / "render_job.rs").read_text(encoding="utf-8")
        self.assertIn('asked["text"].as_f64().unwrap_or(1.0)', job)
        self.assertIn("scale as f32 * crate::theme::TextSize::new(text).factor()", job)
        page = (CRATES / "car-window/src/page/view.rs").read_text(encoding="utf-8")
        self.assertIn("setter.set_scale(room.scale)", page)
        self.assertIn("scale: room.scale", page)

    def test_the_setup_windows_still_is_framed_by_the_windows_own_code(self):
        render = RENDER.read_text(encoding="utf-8")
        setup = SETUP.read_text(encoding="utf-8")
        self.assertIn("crate::chrome::cut(picture, &look.theme, corner, dpi)", render)
        self.assertIn("chrome::cut(&mut picture, &theme, corner, dpi)", setup)
        for source in (render, setup):
            self.assertIn('if still["corner"] == "squircle"', source)
            self.assertIn('Corner::Round(number(&still["radius"]))', source)
            self.assertIn('number(&still["dpi"])', source)

    def test_a_still_is_cut_round_as_the_capture_cuts_it(self):
        rounded = (UI / "chrome.rs").read_text(encoding="utf-8")
        script = (ROOT / "scripts" / "build" / "capture_window.ps1").read_text(encoding="utf-8")
        for step in ("shape::Mask::new(w as usize, h as usize, r.into(), 0.)",
                     "mask.coverage(x as isize, y as isize)", "for row in [y, h - y - 1]",
                     "for col in [x, w - x - 1]", "(f64::from(*alpha) * amount).round() as u8"):
            self.assertIn(step, rounded)
        for step in ("AntiAlias", "HighQuality", "AddArc(0, 0, $d, $d, 180, 90)", "AddArc($cut.Width - $d, 0, $d, $d, 270, 90)",
                     "AddArc($cut.Width - $d, $cut.Height - $d, $d, $d, 0, 90)", "AddArc(0, $cut.Height - $d, $d, $d, 90, 90)",
                     "TextureBrush $cut", "FillPath("):
            self.assertIn(step, script)
        self.assertIn("8.0 * $dpi / 96.0", script)
        self.assertEqual(shots.still_radius(shots.PINNED_DPI), 12)


class NoTitleBarTests(unittest.TestCase):
    """v0.6.24: a still is the window's client area - its caption buttons in it - with the corners cut, and nothing else."""

    def test_the_still_job_is_the_corners_and_the_resolution_alone(self):
        # And, while the Dashboard cuts its own outer corner (brand.WINDOW_SQUIRCLE, on from v0.6.24-beta), that corner's
        # kind: tests/test_gui_window_corner.py holds both sides of the switch.
        from codex_auto_resume import brand
        corner = {"corner": "squircle"} if brand.WINDOW_SQUIRCLE else {}
        self.assertEqual(shots.still_job(shots.PINNED_DPI), dict({"radius": 12, "dpi": shots.PINNED_DPI}, **corner))

    def test_the_render_mode_frames_no_title_bar(self):
        render = RENDER.read_text(encoding="utf-8")
        still = render.split("let still = settings.still.map(", 1)[1].split("let bounds =", 1)[0]
        self.assertIn("let mut picture = shown.clone()", still)
        self.assertIn("window.cut(&mut picture, &open.look, corner, dpi)", still)
        self.assertIn(".write_png(&file, &still, f64::from(dpi))", render)
        self.assertNotRegex(still, r"(?i)caption|title_?bar")
        for source in (render, SETUP.read_text(encoding="utf-8")):
            self.assertNotIn("LoadCaption", source)

    def test_the_kept_title_bars_are_gone_and_nothing_reads_them(self):
        self.assertFalse((ROOT / "scripts" / "build" / "window_frame.py").exists())
        self.assertFalse((ROOT / "scripts" / "build" / "frame").exists())
        readers = []
        for folder in ("build", "scripts", "src", "src/advanced", "src/rust/crates"):
            for path in source_tree.sources(ROOT, folder):
                if path.suffix not in (".py", ".cs", ".ps1", ".rs"):
                    continue
                body = path.read_text(encoding="utf-8", errors="replace")
                # Rust also has a window_frame colour field. Only asset and script references are readers.
                if ("window_frame" in body if path.suffix != ".rs" else
                        re.search(r'window_frame\.py|window-caption\.png|frame/frame\.json', body)):
                    readers.append(path.relative_to(ROOT).as_posix())
        self.assertEqual(readers, [])


class GeneratorTests(unittest.TestCase):
    def test_the_window_is_drawn_at_the_pinned_dpi_even_on_another_display(self):
        for dpi in (96, 192, 0):
            with mock.patch.object(shots, "system_dpi", return_value=dpi) as display:
                self.assertEqual(shots.window_dpi(), shots.PINNED_DPI)
                display.assert_not_called()

    def test_draw_window_only_draws_offscreen_and_refuses_screen_capture(self):
        targets = {"overview": Path("x.png")}
        with mock.patch.object(shots, "render_window_offscreen", return_value="drawn") as drawn:
            self.assertEqual(shots.draw_window(targets, design=None), "drawn")
            drawn.assert_called_once_with(targets, design=None, captured=None)
        with mock.patch.object(shots, "run_jobs") as jobs, mock.patch("sys.stderr"), self.assertRaises(SystemExit) as stop:
            shots.main(["--capture"])
        self.assertNotEqual(stop.exception.code, 0)
        jobs.assert_not_called()

    def test_a_still_drawn_offscreen_is_the_render_jobs_framed_still(self):
        source = shots.render_window_offscreen.__code__.co_names
        for name in ("answers", "still_job", "render", "window_turn", "window_exe", "copy_file"):
            self.assertIn(name, source)
        import inspect
        text = inspect.getsource(shots.render_window_offscreen)
        self.assertIn('"scale": PINNED_SCALE', text)
        self.assertIn('"section"] = "continuation"', text)
        self.assertIn('"light": 0', text)

    def test_staleness_asks_the_drawn_dpi_and_reads_an_older_manifest(self):
        job = {"kind": "window", "locale": "en", "design": None}
        recorded = manifest()
        inputs = dict(recorded["inputs"])
        for older in (True, False):
            copy = json.loads(json.dumps(recorded))
            dpi = copy.pop("window_dpi", None) or copy.get("system_dpi")
            if older:
                copy.pop("window_dpi", None)
                copy["system_dpi"] = dpi
            else:
                copy.pop("system_dpi", None)
                copy["window_dpi"] = dpi
            self.assertIsNone(shots.stale(job, copy, inputs, shots.PINNED_DPI))
            self.assertEqual(shots.stale(job, copy, inputs, 192), "drawn at 144 DPI")

    def test_the_manifest_says_how_the_window_was_drawn(self):
        import inspect
        text = inspect.getsource(shots.main)
        self.assertIn('"window_dpi": dpi', text)
        self.assertIn('"window_drawn": "offscreen"', text)
        self.assertNotIn('"system_dpi": dpi', text)
        self.assertNotIn("--capture", text)
        self.assertIn("scripts/build/motion_window.py", shots.WINDOW_INPUTS)
        # v0.6.24: the title bar once kept from a capture is no input: no window has one.
        for name in ("build/window_frame.py", "build/frame/window-caption.png", "build/frame/frame.json"):
            self.assertNotIn(name, shots.WINDOW_INPUTS)

    def test_every_window_job_is_drawn_at_the_pinned_scale(self):
        import inspect
        import advanced_shots
        import make_install_motion
        import motion_fidelity
        import motion_window
        self.assertIn('"scale": make_screenshots.PINNED_SCALE', inspect.getsource(motion_window.job))
        self.assertIn("_draw(exe,", inspect.getsource(motion_fidelity.check))
        self.assertIn('"scale": make_screenshots.PINNED_SCALE', inspect.getsource(motion_fidelity._draw))
        self.assertIn('"scale": shots.PINNED_SCALE', inspect.getsource(advanced_shots.job))
        self.assertIn('"scale": make_screenshots.PINNED_SCALE', inspect.getsource(make_install_motion.job))
        self.assertIn('"scale": make_screenshots.PINNED_SCALE', inspect.getsource(make_install_motion.check_fidelity))
        self.assertIn('"scale": make_screenshots.PINNED_SCALE', inspect.getsource(make_install_motion.draw_still))
        # v0.6.27-beta.8 (seat picspeed): the motion pass's scheduling, the stills' DPI check with it, moved from
        # make_motion.py into scripts/build/motion_pass.py; make_motion still reads no system DPI.
        for module in ("make_motion", "motion_pass", "advanced_shots"):
            text = (ROOT / "scripts" / "build" / ("%s.py" % module)).read_text(encoding="utf-8")
            self.assertNotIn("system_dpi()", text, module)
        for module in ("motion_pass", "advanced_shots"):
            text = (ROOT / "scripts" / "build" / ("%s.py" % module)).read_text(encoding="utf-8")
            self.assertIn("stills_dpi_problem(recorded)", text, module)


def fair() -> str | None:
    if os.name != "nt":
        return "Windows only"
    if os.environ.get("CAR_PINNED_STILLS") != "1":
        return "draws with this machine's fonts and ClearType: CAR_PINNED_STILLS=1 asks for it"
    import motion_window
    if not motion_window.compiler_available():
        return "the window needs Windows and Cargo"
    return None


@unittest.skipIf(fair() is not None, fair() or "")
class LiveTests(unittest.TestCase):
    def test_the_overview_drawn_offscreen_and_breathed_is_the_committed_picture(self):
        import motion_window
        from codex_auto_resume import l10n
        with tempfile.TemporaryDirectory() as name:
            work = Path(name)
            exe = motion_window.compile_window(work / "exe")
            target = work / "screenshot-dashboard.png"
            with mock.patch.object(shots, "WINDOW_EXE", str(exe)), \
                    mock.patch.dict(os.environ, {l10n.ENV_LANG: "en"}):
                shots.render_window_offscreen({"overview": target})
                record = shots.window_record(target)
            self.assertEqual(record, manifest()["lights"]["assets/screenshot-dashboard.png"])
            shots.breathe_picture(target, record)
            self.assertEqual(target.read_bytes(), (ROOT / "assets" / "screenshot-dashboard.png").read_bytes())


if __name__ == "__main__":
    unittest.main()
