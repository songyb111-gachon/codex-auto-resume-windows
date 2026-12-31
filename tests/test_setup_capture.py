"""Only the offscreen installer job handles a picture, without a desktop window."""
from pathlib import Path
import unittest

INSTALLER = Path(__file__).resolve().parents[1] / "src/rust/crates/car-installer"


class CaptureTests(unittest.TestCase):
    def test_a_capture_is_never_brought_to_the_front(self):
        main = (INSTALLER / "examples/installer_job.rs").read_text(encoding="utf-8")
        self.assertIn("let [path] = args.as_slice() else", main)
        self.assertIn("car_installer::render_job::run(&path)", main)
        job = (INSTALLER / "src/render_job.rs").read_text(encoding="utf-8")
        for source in (main, job):
            self.assertNotRegex(source, r"SetForegroundWindow|BringWindowToTop|foreground\(|live::|ShowWindow")

    def test_the_setup_window_opens_without_taking_the_foreground_under_a_capture(self):
        job = (INSTALLER / "src/render_job.rs").read_text(encoding="utf-8")
        self.assertIn("Bitmap::new(d, width, height, room.scale, Ground::Opaque)", job)
        self.assertIn("picture(&d, &skin, &t, clock, &mut view)?", job)
        self.assertNotRegex(job, r"CreateWindow|HWND|window::open|desktop::|activate\(")
        live = (INSTALLER.parent / "car-setup/src/bin/car-setup-carrier.rs").read_text(encoding="utf-8")
        self.assertIn("car_installer::live::setup", live)
        self.assertNotIn("CODEX_AR_STILL_READY", live)
        self.assertNotIn("render_job::run", live)


if __name__ == "__main__":
    unittest.main()
