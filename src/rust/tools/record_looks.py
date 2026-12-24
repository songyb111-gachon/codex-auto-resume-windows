"""Record what the C# window draws, for the Rust windows to be held to (src/rust/crates/car-ui/tests/looks.rs).

    python -X utf8 src/rust/tools/record_looks.py      # writes src/rust/crates/car-ui/tests/data/looks.txt

The window's own sources (src/gui/) are compiled with one console probe beside them, as tests/squircleprobe.py does. It
shows no window and reads no screen: it asks Soft, Elevation and TextRenderer for a picture in memory and prints it.
What it draws depends on the fonts and the ClearType settings of the PC it runs on; the committed file is of a Windows
11 with neither changed. Run it again only when src/gui/ draws something new, and read the difference before committing it.

A line of the file: the case as it was asked, then the answer, parted by tabs. Pixels are `BBGGRR` for bodies and `BGR`
(sixteen steps a channel) for words, `*n` after one that is repeated.
"""
from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "src"), str(ROOT / "tests")]

import guiscan  # noqa: E402  (the path above)
from squircleprobe import CREATE_NO_WINDOW, CSC  # noqa: E402

OUT = ROOT / "src" / "rust" / "crates" / "car-ui" / "tests" / "data" / "looks.txt"

PROBE = r"""
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

namespace CodexAutoResume
{
    // The look of the C# window, asked of its own code and drawn in memory: no window is made.
    internal static class LookProbe
    {
        static readonly CultureInfo C = CultureInfo.InvariantCulture;
        static double D(string text) { return double.Parse(text, C); }
        static int I(string text) { return int.Parse(text, C); }

        [StructLayout(LayoutKind.Sequential)]
        struct Header { internal int Size, Width, Height; internal short Planes, BitCount; internal int Compression, SizeImage, X, Y, Used, Important; }
        [StructLayout(LayoutKind.Sequential, CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
        struct Metric { internal int Height, Ascent, Descent, InternalLeading, ExternalLeading, AveCharWidth, MaxCharWidth, Weight, Overhang, DigitizedAspectX, DigitizedAspectY;
            internal char FirstChar, LastChar, DefaultChar, BreakChar; internal byte Italic, Underlined, StruckOut, PitchAndFamily, CharSet; }
        [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr dc, ref Header header, uint usage, out IntPtr bits, IntPtr section, uint offset);
        [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
        [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr what);
        [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
        [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr what);
        [DllImport("gdi32.dll")] static extern bool GdiFlush();
        [DllImport("gdi32.dll", CharSet = CharSet.Unicode)] static extern bool GetTextMetricsW(IntPtr dc, out Metric metric);

        delegate void Paints(Graphics g);

        // Drawn as SoftDropList.Face draws: on a bitmap of Windows' own, 24 bits a pixel. BGR rows as they are.
        static byte[] Dib(int width, int height, Paints paint)
        {
            var header = new Header();
            header.Size = Marshal.SizeOf(typeof(Header));
            header.Width = width; header.Height = -height; header.Planes = 1; header.BitCount = 24;
            IntPtr bits, dc = CreateCompatibleDC(IntPtr.Zero);
            IntPtr dib = CreateDIBSection(dc, ref header, 0, out bits, IntPtr.Zero, 0);
            IntPtr old = SelectObject(dc, dib);
            using (Graphics g = Graphics.FromHdc(dc)) paint(g);
            GdiFlush();
            int stride = (width * 3 + 3) & ~3;
            var bytes = new byte[width * height * 3];
            for (int y = 0; y < height; y++) Marshal.Copy(new IntPtr(bits.ToInt64() + (long)y * stride), bytes, y * width * 3, width * 3);
            SelectObject(dc, old); DeleteObject(dib); DeleteDC(dc);
            return bytes;
        }

        static string Hex(byte[] bytes) { return BitConverter.ToString(bytes).Replace("-", ""); }

        static byte[] Bgr(int[] argb)
        {
            var bytes = new byte[argb.Length * 3];
            for (int i = 0; i < argb.Length; i++) { bytes[i * 3] = (byte)argb[i]; bytes[i * 3 + 1] = (byte)(argb[i] >> 8); bytes[i * 3 + 2] = (byte)(argb[i] >> 16); }
            return bytes;
        }

        static void Look(string theme, string design, double scale)
        {
            Palette.AdoptDesign(design);
            Palette.Adopt(theme);
            SettingsForm.AdoptDisplayScale(scale);
            SettingsForm.AdoptTextSize(1.0, 1.0);
        }

        static Font FontOf(string language, string role, double scale)
        {
            SettingsForm.AdoptDisplayScale(scale);
            SettingsForm.AdoptTextSize(1.0, 1.0);
            Font own = SettingsForm.AtDisplayScale(new Font("Segoe UI", 9f, FontStyle.Regular, GraphicsUnit.Point));
            Soft.BaseFont = Typeface.ForLanguage(own, null, language);
            return Soft.RoleFont(role);
        }

        static int Main(string[] args)
        {
            Theme.HighContrastOn = delegate { return false; };
            Console.OutputEncoding = new UTF8Encoding(false);
            foreach (string line in File.ReadAllLines(args[0], Encoding.UTF8))
            {
                string[] w = line.Split('\t');
                if (w[0] == "body")
                {
                    // body theme design recipe scale width height margin
                    Look(w[1], w[2], D(w[4]));
                    int width = I(w[5]), height = I(w[6]), margin = I(w[7]);
                    int[] made = Elevation.Render(w[3], D(w[4]), width, height, margin);
                    Console.Out.WriteLine(Hex(Bgr(made)));
                }
                else if (w[0] == "thing")
                {
                    // thing theme design what scale width height margin: on the card's colour, as Soft draws it.
                    Look(w[1], w[2], D(w[4]));
                    int width = I(w[5]), height = I(w[6]), margin = I(w[7]);
                    var face = new Rectangle(margin, margin, width, height);
                    Console.Out.WriteLine(Hex(Dib(width + 2 * margin, height + 2 * margin, delegate(Graphics g)
                    {
                        g.Clear(Palette.Card);
                        float control = Soft.PxF(Palette.RadiusControl), card = Soft.PxF(Palette.RadiusCard);
                        if (w[3] == "ring") typeof(Soft).GetMethod("Ring", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { g, face, control });
                        else if (w[3] == "well") Soft.InsetWell(g, face, control, false);
                        else if (w[3] == "field") Soft.InsetWell(g, face, control, true);
                        else if (w[3] == "bar") { Soft.Body(g, face, card, Palette.Card, Palette.Line, "card"); SoftCard.Bar(g, face, card, false); }
                        else if (w[3] == "bar-mirrored") { Soft.Body(g, face, card, Palette.Card, Palette.Line, "card"); SoftCard.Bar(g, face, card, true); }
                    })));
                }
                else if (w[0] == "words")
                {
                    // words language role scale room flags ink ground text: room 0 for none.
                    Font font = FontOf(w[1], w[2], D(w[3]));
                    var flags = (TextFormatFlags)I(w[5]);
                    int room = I(w[4]);
                    string text = w[8].Replace("\\n", "\n");
                    text = Soft.Wrap(text, font, room, flags);
                    Size size = TextRenderer.MeasureText(text, font, new Size(room == 0 ? int.MaxValue : room, int.MaxValue), flags);
                    int width = Math.Max(size.Width, room) + 8, height = size.Height + 4;
                    Color ink = ColorTranslator.FromHtml(w[6]), ground = ColorTranslator.FromHtml(w[7]);
                    var metric = new Metric();
                    byte[] made = Dib(width, height, delegate(Graphics g)
                    {
                        g.Clear(ground);
                        TextRenderer.DrawText(g, text, font, new Rectangle(4, 2, width - 8, height - 4), ink, flags);
                        IntPtr dc = g.GetHdc(), made2 = font.ToHfont(), before = SelectObject(dc, made2);
                        GetTextMetricsW(dc, out metric);
                        SelectObject(dc, before); DeleteObject(made2);
                        g.ReleaseHdc(dc);
                    });
                    Console.Out.WriteLine(size.Width + "\t" + size.Height + "\t" + metric.Ascent + "\t" + width + "\t" + height + "\t" + Hex(made));
                }
            }
            return 0;
        }
    }
}
"""

INK, PAPER = "#26282E", "#EEF0F5"
WORD_BREAK, TEXT_BOX, NO_PREFIX, SINGLE_LINE, RIGHT, RIGHT_TO_LEFT = 0x10, 0x2000, 0x800, 0x20, 0x2, 0x20000

LINES = {
    "en": "Retry now Agj 0123, 50% (x)",
    "ko": "이어서 하라고 요청합니다. abc 12",
    "ja": "再試行してください。あいう 12",
    "zh-CN": "立即重试，请稍候 abc",
    "th": "ลองใหม่อีกครั้ง abc",
    "ru": "Повторить сейчас",
    "ar": "أعد المحاولة الآن",
}
PAGES = {
    "en": "This check reads the settings of this computer only, sends nothing anywhere and changes nothing.",
    "ko": "이 검사는 이 컴퓨터의 설정만 읽고, 아무것도 보내지 않으며 아무것도 바꾸지 않습니다.",
    "ar": "يقرأ هذا الفحص إعدادات هذا الكمبيوتر فقط، ولا يرسل شيئًا إلى أي مكان ولا يغير شيئًا.",
}


def cases() -> list[tuple]:
    found: list[tuple] = []
    for theme, one, other in (("light", 1, 1.5), ("dark", 1.5, 1)):
        for recipe, scale in (("card", other), ("control", one), ("inset", other)):
            found.append(("body", theme, "soft", recipe, scale, 90, int(36 * scale), 24))
        for design in ("soft", "classic", "plain"):
            for what, scale in (("ring", one), ("well", one), ("field", other)):
                found.append(("thing", theme, design, what, scale, 90, int(36 * scale), 6))
        for what, scale in (("bar", one), ("bar-mirrored", other)):
            found.append(("thing", theme, "classic", what, scale, 90, int(36 * scale), 6))
    for language, text in LINES.items():
        flags = SINGLE_LINE | NO_PREFIX | (RIGHT_TO_LEFT if language == "ar" else 0)
        found.append(("words", language, "body", 1, 0, flags, INK, PAPER, text))
        found.append(("words", language, "title", 1.5, 0, flags, PAPER, INK, text))
    for language, text in PAGES.items():
        flags = WORD_BREAK | TEXT_BOX | NO_PREFIX | (RIGHT | RIGHT_TO_LEFT if language == "ar" else 0)
        found.append(("words", language, "body", 1.25, 290, flags, INK, PAPER, text))
    return found


def runs(pixels: list[str]) -> str:
    out: list[list] = []
    for each in pixels:
        if out and out[-1][0] == each:
            out[-1][1] += 1
        else:
            out.append([each, 1])
    return " ".join(each if count == 1 else f"{each}*{count}" for each, count in out)


def packed(kind: str, answer: str) -> str:
    *numbers, pixels = answer.split("\t")
    each = [pixels[at : at + 6] for at in range(0, len(pixels), 6)]
    if kind == "words":
        each = ["".join(f"{(int(one[at : at + 2], 16) + 8) // 17:X}" for at in (0, 2, 4)) for one in each]
    return "\t".join([*numbers, runs(each)])


def main() -> int:
    asked = ["\t".join(map(str, case)) for case in cases()]
    with tempfile.TemporaryDirectory(prefix="car-looks-", ignore_cleanup_errors=True) as folder:
        source, program, questions = (Path(folder) / name for name in ("LookProbe.cs", "LookProbe.exe", "cases.txt"))
        source.write_text(PROBE, encoding="utf-8")
        questions.write_text("\n".join(asked), encoding="utf-8")
        references = [f"/reference:{name}.dll" for name in ("System", "System.Drawing", "System.Windows.Forms")]
        compiled = subprocess.run(
            [str(CSC), "/nologo", "/target:exe", "/platform:x64", "/main:CodexAutoResume.LookProbe", f"/out:{program}",
             *references, *map(str, guiscan.sources()), str(source)],
            capture_output=True, creationflags=CREATE_NO_WINDOW, check=False,
        )
        if compiled.returncode:
            print(compiled.stdout.decode("utf-8", "replace")[-4000:], file=sys.stderr)
            return 1
        ran = subprocess.run([str(program), str(questions)], capture_output=True, creationflags=CREATE_NO_WINDOW,
                             timeout=600, check=True)
    answers = ran.stdout.decode("utf-8").splitlines()
    lines = [case + "\t" + packed(case.split("\t")[0], answer) for case, answer in zip(asked, answers, strict=True)]
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(lines)} cases, {OUT.stat().st_size} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
