"""The popup's shadow window is on screen only while the popup is (v0.6.27-beta.3 live acceptance W6, note 11).

On the maintainer's PC the popup lost the foreground to the Dashboard and hid - its card and its shadow window both, as
PopupWindow.Hide does - and when the Dashboard then closed the shadow window stood WS_VISIBLE at the bottom-left above the
taskbar, 237 x 39 px: exactly Windows' minimized-window size (SM_CXMINIMIZED x SM_CYMINIMIZED), so Windows itself had
shown the hidden window minimized. No call of ours did; the shadow's own window procedure (PopupWindow.ShadowProc) now
keeps it hidden whatever shows it while the popup is hidden, and restores it where it was minimized.

The popup is the C# host's PopupWindow with its real windows (tests/rustdiff/hostcardwindow.py, HostProbe.cs
`popup_live`), as tests/test_host_popup_card_window.py drives it: far off every screen at (-32000, -32000), never
activated, destroyed in the test's teardown, run through gui_lock.sh; what Windows did is done to the shadow window from
here with user32 (its minimized place set far off-screen first), and only its state is read - nothing is captured.
"""
from __future__ import annotations

import ctypes
from ctypes import wintypes
import os
from pathlib import Path
import sys
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "tests"), str(ROOT / "tests" / "rustdiff")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import surfacehost  # noqa: E402

if os.name == "nt":
    import hostcardwindow  # noqa: E402
    from codex_auto_resume.ui import popup as tray_popup  # noqa: E402

ON_HOST = unittest.skipUnless(os.name == "nt" and surfacehost.CSC.is_file(), "the host's surfaces need the in-box C# compiler")

OFFSCREEN = (-32000, -32000)
WM_ACTIVATE, WA_INACTIVE = 0x0006, 0
SW_SHOWNOACTIVATE, SW_SHOWMINNOACTIVE, SW_HIDE = 4, 7, 0
SWP_NOSIZE, SWP_NOMOVE, SWP_NOZORDER, SWP_NOACTIVATE, SWP_SHOWWINDOW, SWP_ASYNCWINDOWPOS = 0x1, 0x2, 0x4, 0x10, 0x40, 0x4000
WPF_SETMINPOSITION = 0x1


class WINDOWPLACEMENT(ctypes.Structure):
    _fields_ = [("length", wintypes.UINT), ("flags", wintypes.UINT), ("showCmd", wintypes.UINT),
                ("ptMinPosition", wintypes.POINT), ("ptMaxPosition", wintypes.POINT), ("rcNormalPosition", wintypes.RECT)]


def _user32():
    user32 = ctypes.WinDLL("user32")
    for name in ("IsWindowVisible", "IsIconic"):
        getattr(user32, name).argtypes, getattr(user32, name).restype = [ctypes.c_void_p], wintypes.BOOL
    user32.ShowWindowAsync.argtypes, user32.ShowWindowAsync.restype = [ctypes.c_void_p, ctypes.c_int], wintypes.BOOL
    user32.SetWindowPos.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
                                    ctypes.c_uint]
    user32.SetWindowPos.restype = wintypes.BOOL
    for name in ("GetWindowPlacement", "SetWindowPlacement"):
        getattr(user32, name).argtypes = [ctypes.c_void_p, ctypes.POINTER(WINDOWPLACEMENT)]
        getattr(user32, name).restype = wintypes.BOOL
    user32.GetWindowRect.argtypes = [ctypes.c_void_p, ctypes.POINTER(wintypes.RECT)]
    return user32


@ON_HOST
class ShadowStaysWithThePopupTests(unittest.TestCase):
    def setUp(self):
        patcher = mock.patch.object(tray_popup.theme, "reduced_motion", lambda: True)    # motion has its own tests
        patcher.start()
        self.addCleanup(patcher.stop)
        self.user32 = _user32()

    def make(self):
        from test_tray_popup import EN, FakeControl, WindowsTests
        window = hostcardwindow.HostCardPopup(control=FakeControl(WindowsTests.ROWS), strings=EN)
        self.addCleanup(window.destroy)
        return window

    def hidden_by_the_dashboard(self):
        """Opened far off-screen, then hidden as the foreground going to the Dashboard hides it (WM_ACTIVATE, inactive)."""
        window = self.make()
        window.show(activate=False, origin=OFFSCREEN)
        shadow = window._layers.shadow_hwnd
        self.assertTrue(self.user32.IsWindowVisible(shadow), "shown with the popup")
        window._do(("message", WM_ACTIVATE, WA_INACTIVE, 0))
        self.assertFalse(window.visible)
        self.assertFalse(self.user32.IsWindowVisible(shadow), "hidden with it")
        # Should Windows minimize it, its minimized place is far off every screen, not the bottom-left corner.
        placement = WINDOWPLACEMENT()
        placement.length = ctypes.sizeof(WINDOWPLACEMENT)
        self.assertTrue(self.user32.GetWindowPlacement(shadow, ctypes.byref(placement)))
        placement.flags, placement.showCmd = WPF_SETMINPOSITION, SW_HIDE
        placement.ptMinPosition = wintypes.POINT(*OFFSCREEN)
        self.assertTrue(self.user32.SetWindowPlacement(shadow, ctypes.byref(placement)))
        window.pump(0.1)
        self.assertFalse(self.user32.IsWindowVisible(shadow))
        return window, shadow

    def test_windows_minimizing_the_hidden_shadow_leaves_no_strip_on_the_screen(self):
        window, shadow = self.hidden_by_the_dashboard()
        self.user32.ShowWindowAsync(shadow, SW_SHOWMINNOACTIVE)            # what Windows did as the Dashboard closed
        window.pump(0.3)
        self.assertFalse(self.user32.IsWindowVisible(shadow), "no shadow without the popup")
        self.assertFalse(self.user32.IsIconic(shadow), "and not left minimized for the next opening")
        self.assertFalse(window.visible)

    def test_windows_showing_the_hidden_shadow_leaves_it_hidden(self):
        window, shadow = self.hidden_by_the_dashboard()
        for how in ("show", "move"):
            with self.subTest(how):
                if how == "show":
                    self.user32.ShowWindowAsync(shadow, SW_SHOWNOACTIVATE)
                else:
                    self.user32.SetWindowPos(shadow, None, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
                                             | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS)
                window.pump(0.3)
                self.assertFalse(self.user32.IsWindowVisible(shadow), "no shadow without the popup")

    def test_opened_again_the_shadow_comes_back_round_the_card(self):
        window, shadow = self.hidden_by_the_dashboard()
        self.user32.ShowWindowAsync(shadow, SW_SHOWMINNOACTIVE)
        window.pump(0.3)
        window.show(activate=False, origin=OFFSCREEN)
        window.pump(0.1)
        self.assertTrue(window.visible)
        self.assertTrue(self.user32.IsWindowVisible(shadow), "shown with the popup again")
        self.assertFalse(self.user32.IsIconic(shadow))
        card, margin = window._plan["card"], window._layers.margin
        box = wintypes.RECT()
        with tray_popup._PerMonitorDpi():
            self.user32.GetWindowRect(shadow, ctypes.byref(box))
        self.assertEqual((box.left, box.top, box.right, box.bottom),
                         (OFFSCREEN[0] - margin, OFFSCREEN[1] - margin, OFFSCREEN[0] + card[2] - card[0] + margin,
                          OFFSCREEN[1] + card[3] - card[1] + margin))
        window.hide()
        self.assertFalse(self.user32.IsWindowVisible(shadow))


if __name__ == "__main__":
    unittest.main()
