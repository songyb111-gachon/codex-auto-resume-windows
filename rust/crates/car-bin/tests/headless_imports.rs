//! Gate of v0.6.29's window step W0b (WINDOW-DESIGN.md 3.1 and 6.2): a program that opens no window links no drawing.
//!
//! car-platform's `ui` is off by default, but cargo turns a feature on for every crate it builds together, so a build of
//! the whole workspace gives these programs a car-platform that has it. They call none of it, so nothing of it may be in
//! their import tables: each DLL named there is loaded when the program starts, the Stop hook's included.

use std::collections::BTreeSet;

/// What `ui` draws with.
const DRAWING: [&str; 7] = [
    "d2d1.dll",
    "d3d11.dll",
    "dxgi.dll",
    "dwrite.dll",
    "windowscodecs.dll",
    "dcomp.dll",
    "uiautomationcore.dll",
];

const PROGRAMS: [&str; 4] = [
    env!("CARGO_BIN_EXE_codex-auto-resume"),
    env!("CARGO_BIN_EXE_codex-auto-resume-setup"),
    env!("CARGO_BIN_EXE_codex-auto-resume-mcp"),
    env!("CARGO_BIN_EXE_codex-auto-resume-link"),
];

/// An x64 image, read as the loader reads it.
struct Image(Vec<u8>);

impl Image {
    fn number(&self, at: usize, size: usize) -> usize {
        self.0[at..at + size]
            .iter()
            .rev()
            .fold(0, |sum, byte| sum << 8 | usize::from(*byte))
    }

    /// Where the header after "PE\0\0" starts.
    fn header(&self) -> usize {
        let at = self.number(0x3C, 4);
        assert_eq!(&self.0[at..at + 4], b"PE\0\0");
        at + 4
    }

    /// Where in the file the byte loaded at `rva` is.
    fn offset(&self, rva: usize) -> usize {
        let header = self.header();
        let first = header + 20 + self.number(header + 16, 2);
        (0..self.number(header + 2, 2))
            .map(|section| first + 40 * section)
            .find_map(|section| {
                let start = self.number(section + 12, 4);
                let length = self.number(section + 16, 4);
                (start..start + length)
                    .contains(&rva)
                    .then(|| rva - start + self.number(section + 20, 4))
            })
            .expect("an address in one of the image's sections")
    }

    fn name(&self, rva: usize) -> String {
        let start = self.offset(rva);
        self.0[start..]
            .iter()
            .take_while(|byte| **byte != 0)
            .map(|byte| char::from(byte.to_ascii_lowercase()))
            .collect()
    }

    /// Every DLL its import and delay-load tables name.
    fn imports(&self) -> BTreeSet<String> {
        let optional = self.header() + 20;
        assert_eq!(self.number(optional, 2), 0x20B, "an x64 image");
        let mut found = BTreeSet::new();
        // The table's place in the directory, the size of one entry, where in it the DLL's name is.
        for (table, size, name) in [(1, 20, 12), (13, 32, 4)] {
            let rva = self.number(optional + 112 + 8 * table, 4);
            if rva == 0 {
                continue;
            }
            let mut at = self.offset(rva);
            while self.number(at + name, 4) != 0 {
                found.insert(self.name(self.number(at + name, 4)));
                at += size;
            }
        }
        found
    }
}

#[test]
fn a_program_without_a_window_imports_no_drawing() {
    for program in PROGRAMS {
        let imports = Image(std::fs::read(program).unwrap()).imports();
        assert!(
            imports.contains("kernel32.dll"),
            "{program}: the import table was not read: {imports:?}"
        );
        for drawing in DRAWING {
            assert!(!imports.contains(drawing), "{program} imports {drawing}");
        }
    }
}
