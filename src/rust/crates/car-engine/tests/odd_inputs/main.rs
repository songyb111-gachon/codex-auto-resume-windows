//! What the engine does with a column that is missing, null, of the wrong kind, empty, huge or damaged, and with a read
//! that is refused: one column at a time, through the engine's own entry points, every call and write in its order.
//!
//! The answers in the text files were written by the engine before its records were typed. A case starts with what it says
//! of a sound record. Then each column names the values with that same answer (`=`) and those with another, by number:
//! where it differs, `<was> is`, with `<it>` for the odd value itself.
#[path = "../../../car-policy/tests/byvalue/mod.rs"]
mod byvalue;
mod candidates;
mod carried;
mod changes;
mod claimed;
mod claims;
mod clock;
mod damaged;
mod detection;
mod errands;
mod following;
mod held;
mod hooks;
mod plugged;
mod records;
mod sending;
mod view;
mod watching;
mod world;

use car_engine::{Res, Row};
use car_machine::json::{Str, Value};
use car_machine::pyval::Py;
use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use world::{Reply, Script, shown};

/// One damaged field: `row.state` names the column `state` of what the case calls `row`.
pub struct Odd {
    column: &'static str,
    value: Option<Value>,
}

impl Odd {
    pub fn put(&self, group: &str, mut row: Row) -> Row {
        if let Some(name) = self.name(group) {
            match &self.value {
                Some(value) => row.insert(name.into(), value.clone()),
                None => row.shift_remove(name),
            };
        }
        row
    }

    /// The same for a map that is an answer: `hint` alone names the whole answer.
    pub fn answer(&self, group: &str, row: Row) -> Reply {
        if self.column == group {
            return self.value.clone().ok_or("SourceError");
        }
        Ok(Value::Object(self.put(group, row)))
    }

    /// An answer that is no map.
    pub fn whole(&self, group: &str, usual: Value) -> Reply {
        if self.column == group {
            return self.value.clone().ok_or("SourceError");
        }
        Ok(usual)
    }

    fn name(&self, group: &str) -> Option<&'static str> {
        self.column.strip_prefix(group)?.strip_prefix('.')
    }
}

fn odd_values() -> Vec<(&'static str, Option<Value>)> {
    let huge = car_machine::json::from_str(&format!("1{}", "0".repeat(400))).unwrap();
    vec![
        ("missing", None),
        ("null", Some(Value::Null)),
        ("false", Some(false.into())),
        ("true", Some(true.into())),
        ("0", Some(0.into())),
        ("-0.0", Some(Value::Float(-0.0))),
        ("7", Some(7.into())),
        ("-2", Some((-2).into())),
        ("1.5", Some(Value::Float(1.5))),
        ("later", Some(Value::Float(world::NOW + 500.0))),
        ("nan", Some(Value::Float(f64::NAN))),
        ("inf", Some(Value::Float(f64::INFINITY))),
        ("huge", Some(huge)),
        ("empty", Some("".into())),
        ("word", Some("odd".into())),
        ("surrogate", Some(Value::Str(Str::from_wide(&[0xd800])))),
        ("list", Some(Value::Array(Vec::new()))),
        ("listed", Some(Value::Array(vec![1.into()]))),
        ("map", Some(Value::Object(Row::new()))),
    ]
}

#[derive(Default)]
pub struct Table(String);

impl Table {
    pub fn case(
        &mut self,
        title: &str,
        columns: &[&'static str],
        run: impl Fn(&Odd) -> (Script, Py<String>),
    ) {
        let whole = |odd: &Odd| match catch_unwind(AssertUnwindSafe(|| run(odd))) {
            Err(_) => "PANIC".into(),
            Ok((script, answer)) => {
                let answer = answer.unwrap_or_else(|class| format!("raised {class}"));
                let said = script.said.lock().unwrap().join("\n    ");
                format!("{answer}\n    {said}").replace(world::KEY, "KEY")
            }
        };
        let usual = whole(&Odd {
            column: "",
            value: None,
        });
        let text = &mut self.0;
        writeln!(text, "\n== {title}\n{usual}\n").unwrap();
        let mut told: Vec<String> = Vec::new();
        for &column in columns {
            let mut groups: Vec<(usize, String)> = Vec::new();
            for (label, value) in odd_values() {
                let it = value.as_ref().map(shown);
                let change = changes::between(&usual, &whole(&Odd { column, value }), it);
                let at = if change.is_empty() {
                    0
                } else {
                    let known = told.iter().position(|known| *known == change);
                    known.unwrap_or_else(|| {
                        told.push(change);
                        told.len() - 1
                    }) + 1
                };
                match groups.iter_mut().find(|(known, _)| *known == at) {
                    Some((_, labels)) => {
                        labels.push(' ');
                        labels.push_str(label);
                    }
                    None => groups.push((at, label.into())),
                }
            }
            let groups = groups.iter().map(|(at, labels)| match at {
                0 => format!("= {labels}"),
                _ => format!("#{at} {labels}"),
            });
            let groups = groups.collect::<Vec<_>>().join(" | ");
            writeln!(text, "{column}: {groups}").unwrap();
        }
        for (at, change) in told.iter().enumerate() {
            writeln!(text, "\n#{}\n{}", at + 1, change.trim_end()).unwrap();
        }
    }

    pub fn holds(self, name: &str, written: &str) {
        // The whole of it, on its own lines, is easier to compare than one assertion's two strings.
        if self.0 != written.replace("\r\n", "\n") {
            let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
            std::fs::write(&path, &self.0).unwrap();
            panic!("{name} differs, the whole is in {}", path.display());
        }
    }
}

/// The tables name a fault by its class alone, as they did when that was all the engine answered.
pub fn classed<T>(answer: Res<T>) -> Py<T> {
    answer.map_err(|fault| fault.class())
}

pub fn told(answer: Res<()>) -> Py<String> {
    classed(answer.map(|()| "done".into()))
}

pub fn value(answer: Res<Value>) -> Py<String> {
    classed(answer.map(|value| shown(&value)))
}
