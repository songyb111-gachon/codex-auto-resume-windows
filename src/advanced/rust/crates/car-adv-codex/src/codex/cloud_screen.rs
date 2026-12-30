//! Incremental ConPTY output. Never expose a half-decoded screen.
use car_platform::pseudoconsole::{HEIGHT, WIDTH};
use std::collections::VecDeque;

type Result<T> = std::result::Result<T, ()>;
const BLANK: [char; WIDTH] = [' '; WIDTH];

pub(super) struct Screen {
    rows: VecDeque<[char; WIDTH]>,
    x: usize,
    y: usize,
    saved: (usize, usize),
    utf: Vec<u8>,
    escape: String,
    wrap: bool,
    work: usize,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            rows: VecDeque::from(vec![BLANK; HEIGHT]),
            x: 0,
            y: 0,
            saved: (0, 0),
            utf: Vec::with_capacity(4),
            escape: String::new(),
            wrap: true,
            work: 128 * 1024 * 1024,
        }
    }
}

impl Screen {
    pub(super) fn lines(&self) -> Option<Vec<String>> {
        if !self.utf.is_empty() || !self.escape.is_empty() {
            return None;
        }
        Some(
            self.rows
                .iter()
                .filter_map(|row| {
                    let last = row.iter().rposition(|&c| c != ' ')?;
                    Some(row[..=last].iter().filter(|&&c| c != '\0').collect())
                })
                .collect(),
        )
    }

    pub(super) fn feed(&mut self, input: &[u8]) -> Result<()> {
        for &byte in input {
            if self.utf.is_empty() && byte.is_ascii() {
                self.draw(char::from(byte))?;
            } else {
                self.utf.push(byte);
                match std::str::from_utf8(&self.utf) {
                    Ok(text) => {
                        let c = text.chars().next().ok_or(())?;
                        self.utf.clear();
                        self.draw(c)?;
                    }
                    Err(e) if e.error_len().is_none() && self.utf.len() < 4 => (),
                    Err(_) => return Err(()),
                }
            }
        }
        Ok(())
    }

    fn draw(&mut self, c: char) -> Result<()> {
        if !self.escape.is_empty() {
            if self.escape.len() + c.len_utf8() > 4096 {
                return Err(());
            }
            match self.escape.as_bytes() {
                [27] => match c {
                    '[' | ']' | '(' | ')' => {
                        self.escape.push(c);
                        return Ok(());
                    }
                    '7' => self.saved = (self.x, self.y),
                    '8' => (self.x, self.y) = self.saved,
                    'D' => self.down()?,
                    'E' => {
                        self.x = 0;
                        self.down()?;
                    }
                    'M' if self.y != 0 => self.y -= 1,
                    '=' | '>' => (),
                    'c' => self.reset()?,
                    _ => return Err(()),
                },
                [27, b']', ..] => {
                    if self.escape.ends_with('\x1b') {
                        if c != '\\' {
                            return Err(());
                        }
                    } else if c != '\x07' {
                        self.escape.push(c);
                        return Ok(());
                    }
                    if !self.escape.starts_with("\x1b]0;")
                        && !self.escape.starts_with("\x1b]2;")
                        && !self.escape.starts_with("\x1b]8;")
                    {
                        return Err(());
                    }
                }
                [27, b'(' | b')'] if c == 'B' => (),
                [27, b'[', ..] if ('@'..='~').contains(&c) => {
                    let control = std::mem::take(&mut self.escape);
                    self.csi(&control[2..], c)?;
                    self.escape = control;
                }
                [27, b'[', ..] if (' '..='?').contains(&c) && self.escape.len() < 128 => {
                    self.escape.push(c);
                    return Ok(());
                }
                _ => return Err(()),
            }
            self.escape.clear();
            return Ok(());
        }
        match c {
            '\x1b' => self.escape.push(c),
            '\r' => self.x = 0,
            '\n' => self.down()?,
            '\x08' => self.x = self.x.saturating_sub(1),
            '\x07' => (),
            '\t' => self.x = ((self.x / 8 + 1) * 8).min(WIDTH - 1),
            _ if c.is_control() => return Err(()),
            _ => {
                let width = width(c);
                if width == 0 {
                    return Ok(());
                }
                if self.x + width > WIDTH {
                    if self.wrap {
                        self.x = 0;
                        self.down()?;
                    } else {
                        self.x = WIDTH - width;
                    }
                }
                self.erase(self.x, self.x + width);
                self.rows[self.y][self.x] = c;
                if width == 2 {
                    self.rows[self.y][self.x + 1] = '\0';
                }
                self.x += width;
            }
        }
        Ok(())
    }

    fn charge(&mut self, cells: usize) -> Result<()> {
        self.work = self.work.checked_sub(cells).ok_or(())?;
        Ok(())
    }

    fn down(&mut self) -> Result<()> {
        if self.y + 1 == HEIGHT {
            self.charge(WIDTH)?;
            self.rows.pop_front();
            self.rows.push_back(BLANK);
        } else {
            self.y += 1;
        }
        Ok(())
    }

    fn reset(&mut self) -> Result<()> {
        self.charge(WIDTH * HEIGHT)?;
        self.rows.iter_mut().for_each(|row| *row = BLANK);
        self.x = 0;
        self.y = 0;
        self.saved = (0, 0);
        self.wrap = true;
        Ok(())
    }

    fn erase(&mut self, mut from: usize, mut to: usize) {
        let line = &mut self.rows[self.y];
        if from < WIDTH && line[from] == '\0' {
            from = from.saturating_sub(1);
        }
        if to < WIDTH && line[to] == '\0' {
            to += 1;
        }
        line[from..to].fill(' ');
    }

    fn csi(&mut self, args: &str, end: char) -> Result<()> {
        if let Some(mode) = args.strip_prefix('?') {
            if !matches!(end, 'h' | 'l') {
                return Err(());
            }
            return match mode {
                "1049" | "1047" => self.reset(),
                "7" => {
                    self.wrap = end == 'h';
                    Ok(())
                }
                "1" | "12" | "25" | "1000" | "1002" | "1003" | "1004" | "1006" | "2004"
                | "2026" | "9001" => Ok(()),
                _ => Err(()),
            };
        }
        if end == 'q' && matches!(args, "0 " | "1 " | "2 " | "3 " | "4 " | "5 " | "6 ") {
            return Ok(());
        }
        let mut params = [0usize; 24];
        let mut count = 0;
        for field in args.split(';') {
            if count == params.len()
                || field.len() > 4
                || !field.bytes().all(|b| b.is_ascii_digit())
            {
                return Err(());
            }
            if !field.is_empty() {
                params[count] = field.parse().map_err(|_| ())?;
            }
            count += 1;
        }
        if end == 'm' {
            return Ok(());
        }
        if count > 1 + usize::from(matches!(end, 'H' | 'f')) {
            return Err(());
        }
        let n = params[0].max(1);
        match end {
            'H' | 'f' => {
                self.y = n.min(HEIGHT) - 1;
                self.x = params[1].clamp(1, WIDTH) - 1;
            }
            'G' => self.x = n.min(WIDTH) - 1,
            'd' => self.y = n.min(HEIGHT) - 1,
            'A' => self.y = self.y.saturating_sub(n),
            'B' => self.y = (self.y + n).min(HEIGHT - 1),
            'C' => self.x = (self.x + n).min(WIDTH - 1),
            'D' => self.x = self.x.saturating_sub(n),
            'X' => self.erase(self.x, (self.x + n).min(WIDTH)),
            'K' | 'J' => {
                let (from, to, rows) = match params[0] {
                    0 => (self.x, WIDTH, self.y + 1..HEIGHT),
                    1 => (0, (self.x + 1).min(WIDTH), 0..self.y),
                    2 => (0, WIDTH, 0..HEIGHT),
                    _ => return Err(()),
                };
                self.erase(from, to);
                if end == 'J' {
                    self.charge(WIDTH * rows.len())?;
                    for y in rows {
                        self.rows[y] = BLANK;
                    }
                }
            }
            _ => return Err(()),
        }
        Ok(())
    }
}

/// Whether a line of [`Screen::lines`] may have been cut at the right edge. A wide character that no longer
/// fits leaves the last column blank, so the last two columns count.
pub(super) fn reaches_edge(line: &str) -> bool {
    line.chars().map(width).sum::<usize>() + 1 >= WIDTH
}

// Combining marks and selectors occupy no separate cell. Wide continuations
// are explicit so a partial erase cannot leave half a row marker.
fn width(c: char) -> usize {
    match c as u32 {
        0x300..=0x36f
        | 0x1ab0..=0x1aff
        | 0x1dc0..=0x1dff
        | 0x200d
        | 0x20d0..=0x20ff
        | 0xfe00..=0xfe0f
        | 0xfe20..=0xfe2f
        | 0xe0100..=0xe01ef => 0,
        0x1100..=0x115f
        | 0x2329..=0x232a
        | 0x2e80..=0xa4cf
        | 0xac00..=0xd7a3
        | 0xf900..=0xfaff
        | 0xfe10..=0xfe19
        | 0xfe30..=0xfe6f
        | 0xff01..=0xff60
        | 0xffe0..=0xffe6
        | 0x1f300..=0x1faff
        | 0x20000..=0x3fffd => 2,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_every_byte_including_wide_cells_and_escape_terminators() {
        let mut screen = Screen::default();
        for b in "\x1b]0;discard\x1b\\\x1b[?1049h한e\u{301}☁️x\x1b[2;3Habc\x1b[2D\x1b[K!".bytes()
        {
            screen.feed(&[b]).unwrap();
        }
        assert_eq!(screen.lines().unwrap(), ["한e☁x", "  a!"]);
        screen.feed(b"\x1b[1;2H\x1b[1J").unwrap();
        assert_eq!(screen.lines().unwrap(), ["  e☁x", "  a!"]);
    }

    #[test]
    fn incomplete_is_never_a_frame_and_unknown_changes_fail_closed() {
        for sequence in [b"\x1b[".as_slice(), b"\xf0\x9f", b"\x1b]0;"] {
            let mut screen = Screen::default();
            screen.feed(sequence).unwrap();
            assert!(screen.lines().is_none());
        }
        for bad in [
            b"\xff".as_slice(),
            b"\x1b[9999999H",
            b"\x1b[?42h",
            b"\x1b[1L",
            b"\x1b[1;2;3H",
        ] {
            assert!(Screen::default().feed(bad).is_err());
        }
        let mut screen = Screen::default();
        screen.feed(b"\x1b]").unwrap();
        assert!(screen.feed(&[b'a'; 4096]).is_err());
    }

    #[test]
    fn wrapping_scroll_and_alternate_screen_discard_old_text() {
        let mut screen = Screen::default();
        screen.feed(b"hidden\x1b[?1049h\x1b[400;170Hxy").unwrap();
        assert_eq!(
            screen.lines().unwrap(),
            [format!("{}x", " ".repeat(169)), "y".into()]
        );
        screen.feed(b"\x1b[?1049l").unwrap();
        assert!(screen.lines().unwrap().is_empty());
    }
}
