r"""v0.6.20 (the maintainer, 2026-10-30): in the README's first motion the Timeline dialog did not wear the product's icon.

Two causes, both in how the pictures are made; the real window was never affected (Windows draws a title bar's icon):

* The motion's own build of the window (scripts/build/motion_window.compile_window) wrote the exe into a scratch folder with no
  codex-auto-resume.ico beside it. The window loads its icon from that file (SettingsForm: BaseDirectory) and the Timeline
  dialog takes the window's (`dialog.Icon = Icon`), so WindowRender painted Windows' default form icon. compile_window now
  embeds the icon (`/win32icon`, as scripts/build/make_gui.ps1 does) and puts the same file beside the exe.
* With the icon there, the dialog showed a square of coloured noise: every image in the .ico is PNG-compressed, and
  System.Drawing's Icon paints such an image as noise offscreen - DrawIcon, ToBitmap and a resized Icon alike.
  WindowRender.IconImage decodes the PNG image itself, and PaintDialog draws that.

The build test compiles the Rust window job. The pixel test asks its native loader for the 24 px
icon, then holds it to the .ico's own 24 px image. Run on its own.

Since 2026-11-01 (the maintainer: a window opened inside the app has no icon) the Timeline dialog wears none - the picture of it
draws none (RenderDialog) - and IconImage serves the picture of whatever window does carry one. Since v0.6.24 no window
has Windows' title bar at all (src/gui/SoftChrome.cs), so PaintDialog draws no title bar and no icon either.
"""
from __future__ import annotations

import os
from pathlib import Path
import struct
import sys
import tempfile
import unittest
import zlib

import guiscan

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / "scripts" / "build") not in sys.path:
    sys.path.insert(0, str(ROOT / "scripts" / "build"))

import motion_window  # noqa: E402

ICON = ROOT / "assets" / "codex-auto-resume.ico"


def png_pixels(raw: bytes) -> tuple:
    """(width, height, [(r, g, b, a), ...]) of an 8-bit RGB or RGBA PNG, stdlib only."""
    at, header, data = 8, None, b""
    while at < len(raw):
        length = struct.unpack(">I", raw[at:at + 4])[0]
        kind, body = raw[at + 4:at + 8], raw[at + 8:at + 8 + length]
        if kind == b"IHDR":
            header = struct.unpack(">IIBB", body[:10])
        elif kind == b"IDAT":
            data += body
        at += 12 + length
    width, height, depth, colour = header
    bpp = {6: 4, 2: 3}[colour]
    flat, stride, prev, out, at = zlib.decompress(data), width * bpp, bytearray(width * bpp), [], 0
    for _ in range(height):
        kind, line = flat[at], bytearray(flat[at + 1:at + 1 + stride])
        at += 1 + stride
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b, c = prev[i], (prev[i - bpp] if i >= bpp else 0)
            if kind == 1:
                line[i] = (line[i] + a) & 255
            elif kind == 2:
                line[i] = (line[i] + b) & 255
            elif kind == 3:
                line[i] = (line[i] + ((a + b) >> 1)) & 255
            elif kind == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        out += [tuple(line[x:x + bpp]) + ((255,) if bpp == 3 else ()) for x in range(0, stride, bpp)]
        prev = line
    return width, height, out


def ico_png(size: int) -> bytes:
    """The PNG image the product's .ico holds for `size` px."""
    raw = ICON.read_bytes()
    for i in range(struct.unpack("<H", raw[4:6])[0]):
        side, _, _, _, _, _, length, offset = struct.unpack("<BBBBHHII", raw[6 + 16 * i:22 + 16 * i])
        if (side or 256) == size:
            return raw[offset:offset + length]
    raise AssertionError("the icon holds no %d px image" % size)


class BuildTests(unittest.TestCase):
    @unittest.skipUnless(motion_window.compiler_available(), "needs Windows and Cargo")
    def test_the_motions_window_has_the_products_icon_and_draws_it_whole(self):
        with tempfile.TemporaryDirectory() as name:
            work = Path(name)
            exe = motion_window.compile_window(work / "window")
            beside = exe.parent / "codex-auto-resume.ico"
            self.assertTrue(beside.is_file(), "the window the motion draws has no icon beside it")
            self.assertEqual(beside.read_bytes(), ICON.read_bytes(), "the icon beside it is the product's own")

            # The Rust window loads its adjacent icon with LoadImageW, not a managed IconImage method.
            # Ask the same Windows loader for exactly 24 pixels and read the returned colour bitmap.
            from ctypes import WinDLL, byref, c_void_p, create_string_buffer, sizeof, Structure, wintypes
            user = WinDLL("user32", use_last_error=True)
            gdi = WinDLL("gdi32", use_last_error=True)
            user.LoadImageW.restype = c_void_p
            user.GetDC.restype = c_void_p

            class Info(Structure):
                _fields_ = [("icon", wintypes.BOOL), ("x", wintypes.DWORD), ("y", wintypes.DWORD),
                            ("mask", c_void_p), ("colour", c_void_p)]

            handle = c_void_p(user.LoadImageW(None, str(beside), 1, 24, 24, 0x10))
            self.assertTrue(handle)
            info = Info()
            dc = c_void_p(user.GetDC(None))
            try:
                self.assertTrue(user.GetIconInfo(handle, byref(info)))
                header = create_string_buffer(40)
                struct.pack_into("<IiiHH", header, 0, sizeof(header), 24, -24, 1, 32)
                pixels = create_string_buffer(24 * 24 * 4)
                self.assertEqual(gdi.GetDIBits(dc, c_void_p(info.colour), 0, 24, pixels, header, 0), 24)
                drawn = [(r, g, b, a) for b, g, r, a in struct.iter_unpack("BBBB", pixels.raw)]
                width, height = 24, 24
            finally:
                for bitmap in (info.colour, info.mask):
                    if bitmap:
                        gdi.DeleteObject(c_void_p(bitmap))
                user.ReleaseDC(None, dc)
                user.DestroyIcon(handle)

            want_width, want_height, wanted = png_pixels(ico_png(24))
            self.assertEqual((width, height), (want_width, want_height))
            # Windows stores premultiplied BGRA in the HICON.
            wanted = [(round(r * a / 255), round(g * a / 255), round(b * a / 255), a) for r, g, b, a in wanted]
            worst = max(max(abs(p - q) for p, q in zip(one, other))
                        for one, other in zip(drawn, wanted) if other[3] > 0)
            self.assertLessEqual(worst, 2, "the icon a picture draws is the .ico's own 24 px image, not noise")


class SourceTests(unittest.TestCase):
    def test_the_window_loads_its_icon_from_the_file_beside_it(self):
        body = guiscan.type_body("SettingsForm", "src/gui/SettingsApp.cs")
        self.assertIn('Path.Combine(root, "codex-auto-resume.ico")', body)
        self.assertIn("Icon = new Icon(icon);", body)

    def test_the_timeline_dialog_wears_no_icon_and_a_picture_of_it_draws_none(self):
        # The maintainer, 2026-11-01: a window opened inside the app has no icon (tests/test_gui_dialog_icons.py). The window's
        # own icon is still loaded above, for its title bar and the taskbar.
        body = guiscan.member_body("SettingsForm", "BuildTimeline")
        self.assertIn("Soft.DialogBar(dialog);", body)
        self.assertNotIn("dialog.Icon", body)
        render = guiscan.member_body("SettingsForm", "RenderDialog")
        self.assertNotIn("form.Icon", render, "v0.6.24: no title bar is drawn round it, so no icon is read for one")

    def test_a_rendered_dialog_draws_no_title_bar_and_no_icon(self):
        """v0.6.24: no window has Windows' title bar; the dialog's own title card is in the picture of its client area.
        IconImage still serves a picture of whatever carries the product's icon (the pixel test above)."""
        body = guiscan.member_body("SettingsForm", "PaintDialog")
        self.assertNotIn("IconImage(", body)
        self.assertNotIn("DrawIcon(", body)


if __name__ == "__main__":
    unittest.main()
