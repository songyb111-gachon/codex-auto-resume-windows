//! How large a text is. [`Measure`] is asked by the layout; DirectWrite answers it, or a table recorded from it.
//!
//! A test that lays out words on a machine without this product's faces would test that machine's faces. [`Recorded`]
//! answers from a file of what DirectWrite said once ([`Recorder`]), so such a test is the same everywhere. A question
//! the file has no answer to is written down ([`Recorded::unknown`]) and the test fails with it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write;

use car_platform::ui::DrawError;
use car_platform::ui::text::{Align, Extent, Fit, Setting, Style, Typesetter, Weight};

pub trait Measure {
    /// How much room `text` takes, laid out by `setting`.
    fn extent(&self, text: &str, setting: &Setting) -> Extent;

    /// The narrowest room its words go in unbroken.
    fn narrowest(&self, text: &str, style: Style) -> f32;

    /// The first question since this was last called that could not be answered: the sizes given for it are none, and
    /// what was laid out with them has to be laid out again.
    fn take_failed(&self) -> Option<DrawError> {
        None
    }
}

/// A text DirectWrite cannot lay out takes no room, and [`Measure::take_failed`] says why.
impl Measure for Typesetter {
    fn extent(&self, text: &str, setting: &Setting) -> Extent {
        self.paragraph(text, setting)
            .map(|made| made.extent())
            .map_err(|error| self.fail(error))
            .unwrap_or_default()
    }

    fn narrowest(&self, text: &str, style: Style) -> f32 {
        self.paragraph(text, &Setting::line(style))
            .and_then(|made| made.narrowest())
            .map_err(|error| self.fail(error))
            .unwrap_or_default()
    }

    fn take_failed(&self) -> Option<DrawError> {
        Typesetter::take_failed(self)
    }
}

/// One question, as a line of the file has it. Where a line stands changes nothing about its size.
fn question(text: &str, setting: Option<&Setting>, style: Style) -> String {
    let weight = match style.weight {
        Weight::Regular => "regular",
        Weight::Strong => "strong",
    };
    let asked = match setting {
        None => "narrowest".to_owned(),
        Some(setting) => {
            let fit = match setting.fit {
                Fit::Line => "line",
                Fit::Ellipsis => "ellipsis",
                Fit::Words => "words",
            };
            debug_assert!(matches!(
                setting.align,
                Align::Start | Align::Centre | Align::End
            ));
            format!("{fit} {:?}", setting.room)
        }
    };
    format!("{:?} {weight} {asked} {text:?}", style.size)
}

/// Asks another, and keeps what it said.
pub struct Recorder<'a> {
    asked: &'a dyn Measure,
    said: RefCell<BTreeMap<String, Extent>>,
}

impl<'a> Recorder<'a> {
    pub fn new(asked: &'a dyn Measure) -> Recorder<'a> {
        Recorder {
            asked,
            said: RefCell::default(),
        }
    }

    /// The file [`Recorded::read`] reads.
    pub fn table(&self) -> String {
        let mut file = String::new();
        for (question, said) in self.said.borrow().iter() {
            // Writing to a String cannot fail.
            let _ = writeln!(
                file,
                "{:?} {:?} {} {question}",
                said.width, said.height, said.lines
            );
        }
        file
    }
}

impl Measure for Recorder<'_> {
    fn extent(&self, text: &str, setting: &Setting) -> Extent {
        let said = self.asked.extent(text, setting);
        let question = question(text, Some(setting), setting.style);
        self.said.borrow_mut().insert(question, said);
        said
    }

    fn narrowest(&self, text: &str, style: Style) -> f32 {
        let width = self.asked.narrowest(text, style);
        self.said.borrow_mut().insert(
            question(text, None, style),
            Extent {
                width,
                ..Extent::default()
            },
        );
        width
    }

    fn take_failed(&self) -> Option<DrawError> {
        self.asked.take_failed()
    }
}

/// Answers from a recorded file.
#[derive(Debug, Default)]
pub struct Recorded {
    said: BTreeMap<String, Extent>,
    unknown: RefCell<Vec<String>>,
}

impl Recorded {
    /// None for a file that is not one of [`Recorder::table`]'s.
    pub fn read(file: &str) -> Option<Recorded> {
        let said = file
            .lines()
            .map(|line| {
                let mut parts = line.splitn(4, ' ');
                let width = parts.next()?.parse().ok()?;
                let height = parts.next()?.parse().ok()?;
                let lines = parts.next()?.parse().ok()?;
                let extent = Extent {
                    width,
                    height,
                    lines,
                };
                Some((parts.next()?.to_owned(), extent))
            })
            .collect::<Option<_>>()?;
        Some(Recorded {
            said,
            unknown: RefCell::default(),
        })
    }

    /// The questions that had no answer.
    pub fn unknown(&self) -> Vec<String> {
        self.unknown.borrow().clone()
    }

    fn answer(&self, question: String) -> Extent {
        match self.said.get(&question) {
            Some(said) => *said,
            None => {
                self.unknown.borrow_mut().push(question);
                Extent::default()
            }
        }
    }
}

impl Measure for Recorded {
    fn extent(&self, text: &str, setting: &Setting) -> Extent {
        self.answer(question(text, Some(setting), setting.style))
    }

    fn narrowest(&self, text: &str, style: Style) -> f32 {
        self.answer(question(text, None, style)).width
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use car_platform::ui::Drawing;
    use car_platform::ui::text::Reading;

    #[test]
    fn a_recorded_answer_is_the_answer() {
        let setter = Typesetter::new(&Drawing::new().unwrap(), "ko", Reading::LeftToRight);
        let style = Style {
            size: 12.0,
            weight: Weight::Regular,
        };
        let texts = ["이어서 하라고 요청합니다.", "a \"quoted\"\nline", ""];
        let recorder = Recorder::new(&setter);
        let ask = |measure: &dyn Measure| {
            texts.map(|text| {
                (
                    measure.extent(text, &Setting::words(style, 70.0)),
                    measure.extent(text, &Setting::line(style)),
                    measure.narrowest(text, style),
                )
            })
        };
        let said = ask(&recorder);
        let recorded = Recorded::read(&recorder.table()).unwrap();
        assert_eq!(ask(&recorded), said);
        assert!(recorded.unknown().is_empty());
        assert_eq!(recorded.narrowest("other", style), 0.0);
        assert_eq!(recorded.unknown().len(), 1);
        assert!(Recorded::read("not a table").is_none());
    }
}
