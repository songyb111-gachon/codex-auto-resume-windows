"""The card laid on a clear canvas row by row, each row made once (scripts/build/motion_card.py `lay_clear`), is the same bytes
as the whole layers laid on a whole stack by make_screenshots' `_over` and unpremultiplied row by row - the way it was
laid up to v0.6.27-beta.7, kept here as `reference_lay_clear`.

Held on the committed stills (the clear notification card with its shadow, a card of another design, the popup) and on
made-up layers that reach every branch: covered, clear and partly covered pixels, channels over their coverage, layers
partly off the canvas, every alpha, and canvases clear, opaque and partly covered. Nothing is drawn.
"""
from __future__ import annotations

import random
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "src"), str(ROOT / "scripts" / "build")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import make_screenshots  # noqa: E402
import motion_card  # noqa: E402
from motion_card import Layer  # noqa: E402


def reference_lay_clear(canvas, canvas_width, canvas_height, layers, alpha=1.0):
    """scripts/build/motion_card.py `lay_clear` as v0.6.27-beta.7 had it, line for line."""
    level = max(0, min(255, int(round(alpha * 255))))
    if level == 0:
        return
    stack = bytearray(canvas_width * canvas_height * 4)
    left, top, right, bottom = canvas_width, canvas_height, 0, 0
    for layer in layers:
        pixels, width = layer.pixels, layer.width
        if level != 255:
            pixels = pixels.translate(bytes((value * level + 127) // 255 for value in range(256)))
        x0, y0 = max(0, layer.left), max(0, layer.top)
        x1, y1 = min(canvas_width, layer.left + width), min(canvas_height, layer.top + layer.height)
        if x0 >= x1 or y0 >= y1:
            continue
        cut = pixels
        if (x0, y0, x1, y1) != (layer.left, layer.top, layer.left + width, layer.top + layer.height):
            cut = b"".join(pixels[((y - layer.top) * width + x0 - layer.left) * 4:
                                  ((y - layer.top) * width + x1 - layer.left) * 4] for y in range(y0, y1))
        make_screenshots._over(stack, canvas_width, cut, x1 - x0, y1 - y0, x0, y0)
        left, top, right, bottom = min(left, x0), min(top, y0), max(right, x1), max(bottom, y1)
    for y in range(top, bottom):
        start = (y * canvas_width + left) * 4
        source = stack[start:start + (right - left) * 4]
        if source[3::4].count(0) == right - left:
            continue
        under = canvas[start:start + (right - left) * 4]
        if under[3::4].count(0) == right - left:
            rgb, cover = make_screenshots.unpremultiply(bytes(source))
            row = bytearray(len(source))
            row[0::4], row[1::4], row[2::4], row[3::4] = rgb[0::3], rgb[1::3], rgb[2::3], cover
            canvas[start:start + len(row)] = row
            continue
        for x in range(right - left):
            at = x * 4
            blue, green, red, cover = source[at:at + 4]
            if cover == 0:
                continue
            keep = 255 - cover
            held = under[at + 3]
            total = cover + (held * keep + 127) // 255
            for channel, colour in enumerate((red, green, blue)):
                laid = colour + ((under[at + channel] * held + 127) // 255 * keep + 127) // 255
                canvas[start + at + channel] = min(255, (laid * 255 + total // 2) // total)
            canvas[start + at + 3] = total


def premultiplied(path, box=None) -> tuple:
    """(BGRA premultiplied bytes, width, height) of a committed picture, or of `box` (left, top, right, bottom) of it."""
    width, height, rgb, alpha = make_screenshots.read_png(ROOT / path)
    left, top, right, bottom = box or (0, 0, width, height)
    out = bytearray()
    for y in range(top, bottom):
        for x in range(left, right):
            at = y * width + x
            cover = 255 if alpha is None else alpha[at]
            red, green, blue = rgb[at * 3:at * 3 + 3]
            out += bytes(((blue * cover + 127) // 255, (green * cover + 127) // 255, (red * cover + 127) // 255, cover))
    return bytes(out), right - left, bottom - top


def made_up(seed, width, height, *, wild=False) -> bytes:
    """Premultiplied BGRA with runs of covered, clear and partly covered pixels; `wild` puts channels over their
    coverage, which only the clamps keep in a byte."""
    chance = random.Random(seed)
    out = bytearray()
    kind = 0
    for _index in range(width * height):
        if chance.random() < 0.15:
            kind = chance.randrange(3)
        cover = (255, 0, chance.randrange(1, 255))[kind]
        if wild:
            out += bytes(chance.randrange(256) for _ in range(3)) + bytes((cover,))
        else:
            out += bytes(chance.randrange(cover + 1) for _ in range(3)) + bytes((cover,))
    return bytes(out)


def canvas_of(kind, width, height, seed=7) -> bytearray:
    chance = random.Random(seed)
    if kind == "clear":
        return bytearray(width * height * 4)
    if kind == "clear with colour":
        return bytearray(b"".join(bytes((chance.randrange(256), 9, 200, 0)) for _ in range(width * height)))
    if kind == "strip":
        canvas = bytearray(width * height * 4)
        for y in range(height * 2 // 3, height):
            canvas[y * width * 4:(y + 1) * width * 4] = bytes((238, 240, 243, 255)) * width
        return canvas
    return bytearray(b"".join(bytes((chance.randrange(256), chance.randrange(256), chance.randrange(256),
                                     chance.choice((0, 255, chance.randrange(256))))) for _ in range(width * height)))


class SameBytesTests(unittest.TestCase):
    def setUp(self):
        motion_card._ROWS.clear()

    def same(self, canvas, width, height, layers, alpha, label):
        old, new = bytearray(canvas), bytearray(canvas)
        reference_lay_clear(old, width, height, layers, alpha)
        motion_card.lay_clear(new, width, height, layers, alpha)
        self.assertEqual(bytes(new), bytes(old), label)
        # Again, every row now made before: the same bytes from what was kept.
        again = bytearray(canvas)
        motion_card.lay_clear(again, width, height, layers, alpha)
        self.assertEqual(bytes(again), bytes(old), label + " (kept rows)")

    def test_the_committed_card_and_its_shadow_on_every_canvas_at_every_alpha(self):
        shadow, width, height = premultiplied("docs/images/notification-card.png", (0, 0, 776, 140))
        body, body_width, body_height = premultiplied("docs/images/design-plain-card.png", (40, 20, 420, 110))
        canvas_width, canvas_height = 560, 150
        for kind in ("clear", "clear with colour", "strip", "anything"):
            canvas = canvas_of(kind, canvas_width, canvas_height)
            for alpha in (1.0, 0.5, 0.02, 0.0):
                for at in ((-120, 4), (30, 20), (400, -30)):
                    layers = (Layer(shadow, width, height, at[0], at[1]),
                              Layer(body, body_width, body_height, at[0] + 60, at[1] + 30))
                    with self.subTest(kind=kind, alpha=alpha, at=at):
                        self.same(canvas, canvas_width, canvas_height, layers, alpha, "%s %s %s" % (kind, alpha, at))

    def test_the_committed_popup_laid_alone_and_off_every_edge(self):
        popup, width, height = premultiplied("docs/images/tray-popup.png", (300, 600, 500, 700))
        for at in ((0, 0), (-50, -20), (120, 60), (300, 0), (0, 200)):
            canvas = canvas_of("strip", 240, 120)
            with self.subTest(at=at):
                self.same(canvas, 240, 120, (Layer(popup, width, height, at[0], at[1]),), 1.0, str(at))

    def test_made_up_layers_reach_every_branch(self):
        for seed in range(6):
            wild = seed % 2 == 1
            shadow = Layer(made_up(seed, 37, 23, wild=wild), 37, 23, -5 + seed, 3 - seed)
            body = Layer(made_up(seed + 100, 19, 11, wild=wild), 19, 11, 6, 5 + seed)
            for kind in ("clear", "clear with colour", "strip", "anything"):
                for alpha in (1.0, 0.73, 0.004):
                    with self.subTest(seed=seed, kind=kind, alpha=alpha):
                        self.same(canvas_of(kind, 30, 24, seed), 30, 24, (shadow, body), alpha,
                                  "%d %s %s" % (seed, kind, alpha))

    def test_kept_rows_are_let_go_and_made_again_the_same(self):
        shadow = Layer(made_up(3, 20, 40), 20, 40, 0, 0)
        held = motion_card.ROWS_HELD
        try:
            motion_card.ROWS_HELD = 7
            self.same(canvas_of("strip", 20, 40), 20, 40, (shadow,), 1.0, "rows let go")
            self.assertLessEqual(len(motion_card._ROWS), 7)
        finally:
            motion_card.ROWS_HELD = held

    def test_every_coverage_starting_a_run_is_laid_as_the_still_lays_it(self):
        """A run of partly covered pixels may start at any coverage, 254 and 1 too, and end against a covered one."""
        for cover in range(256):
            row = b"".join(bytes((min(cover, 200), 7, min(cover, 90), alpha))
                           for alpha in (cover, cover, 255, 255, cover, 0, cover, 254, 1, 255))
            ground = bytearray(made_up(cover, 12, 1, wild=True))
            old = bytearray(ground)
            make_screenshots._over(old, 12, row, 10, 1, 1, 0)
            motion_card.over_row(ground, 4, row)
            with self.subTest(cover=cover):
                self.assertEqual(bytes(ground), bytes(old))

    def test_the_row_pieces_are_the_still_functions_on_one_row(self):
        row = made_up(9, 64, 1, wild=True)
        ground = bytearray(made_up(10, 80, 1, wild=True))
        old = bytearray(ground)
        make_screenshots._over(old, 80, row, 64, 1, 9, 0)
        motion_card.over_row(ground, 9 * 4, row)
        self.assertEqual(bytes(ground), bytes(old))
        source, _width, _height = premultiplied("docs/images/notification-card.png", (0, 200, 776, 201))
        rgb, cover = make_screenshots.unpremultiply(source)
        interleaved = bytearray(len(source))
        interleaved[0::4], interleaved[1::4], interleaved[2::4], interleaved[3::4] = rgb[0::3], rgb[1::3], rgb[2::3], cover
        self.assertEqual(motion_card.straight_row(source), bytes(interleaved))


class ClearPictureTests(unittest.TestCase):
    """The popup's and the hover card's pictures made straight (motion_card.clear_rgba, scripts/build/motion_popup.py,
    motion_tip.py): make_screenshots.clear_rgba's bytes, from made rows and from kept ones."""

    def test_the_committed_popup_and_made_up_pictures_are_the_stills_bytes(self):
        motion_card._STRAIGHT.clear()
        popup, width, _height = premultiplied("docs/images/tray-popup.png", (0, 0, 808, 160))
        cases = {"popup": (popup, width), "made up": (made_up(4, 41, 17), 41),
                 "made up, wild": (made_up(5, 41, 17, wild=True), 41)}
        for label, (bgra, wide) in cases.items():
            expected = make_screenshots.clear_rgba(bgra)
            with self.subTest(label):
                self.assertEqual(motion_card.clear_rgba(bgra, wide), expected)
                self.assertEqual(motion_card.clear_rgba(bytearray(bgra), wide), expected, "kept rows")
                # A width that is not the picture's own only rows it otherwise: the same pixels.
                self.assertEqual(motion_card.clear_rgba(bgra, wide + 3), expected)


if __name__ == "__main__":
    unittest.main()
