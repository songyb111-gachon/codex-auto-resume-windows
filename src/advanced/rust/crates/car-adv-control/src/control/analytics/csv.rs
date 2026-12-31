//! The analytics card's CSV file, written to the path the person chose.

use std::borrow::Cow;

use super::*;

static MISSING: Value = Value::Null;
static UNKNOWN: Str = Str::lit("~");

fn at<'a>(row: &'a Map, name: &str) -> &'a Value {
    row.get(name).unwrap_or(&MISSING)
}

struct ProjectRow<'a> {
    key: &'a Value,
    label: &'a Value,
    lifetime: &'a Value,
}

impl<'a> ProjectRow<'a> {
    fn read(project: &'a Value) -> Self {
        let field = |name| match project {
            Value::Object(fields) => at(fields, name),
            _ => &MISSING,
        };
        Self {
            key: field("key"),
            label: field("label"),
            lifetime: field("lifetime"),
        }
    }
}

struct DailyRow<'a> {
    day: &'a Value,
    digest: &'a Value,
    totals: [Value; NUMBERS.len()],
}

impl<'a> DailyRow<'a> {
    fn includes(&self, day: &Value, digest: &Value) -> bool {
        pyval::eq(self.day, day) && pyval::eq(self.digest, digest) && same_kind(self.digest, digest)
    }

    fn sort_key(&self) -> (&'a Str, &'a Str) {
        let day = match self.day {
            Value::Str(day) => day,
            _ => &UNKNOWN,
        };
        let digest = match self.digest {
            Value::Str(digest) if !digest.is_empty() => digest,
            _ => &UNKNOWN,
        };
        (day, digest)
    }
}

fn csv(runtime: &dyn Context, days: i64) -> Result<(String, usize)> {
    let now = runtime.now();
    // The card shows some of the projects. The file has every one of them.
    let (found, _) = aggregate(runtime, days, now, usize::MAX)?;
    let projects: Vec<ProjectRow<'_>> = match at(&found, "projects") {
        Value::Array(items) => items.iter().map(ProjectRow::read).collect(),
        _ => Vec::new(),
    };
    let token_rows = if matches!(at(&found, "route"), Value::Str(way) if way.as_str() == Some("per_day"))
    {
        token_days(runtime, now, days)?
    } else {
        Vec::new()
    };
    let mut per_day: Vec<DailyRow<'_>> = Vec::new();
    for row in &token_rows {
        let day = at(row, "day");
        let digest = at(row, "project_digest");
        let index = per_day
            .iter()
            .position(|entry| entry.includes(day, digest))
            .unwrap_or_else(|| {
                per_day.push(DailyRow {
                    day,
                    digest,
                    totals: std::array::from_fn(|_| int(0)),
                });
                per_day.len() - 1
            });
        for (total, name) in per_day[index].totals.iter_mut().zip(NUMBERS) {
            *total = add(total, at(row, name))?;
        }
    }
    per_day.sort_by_key(DailyRow::sort_key);
    Ok(table(&per_day, &projects))
}

fn table(per_day: &[DailyRow<'_>], projects: &[ProjectRow<'_>]) -> (String, usize) {
    let mut written = String::from("\u{feff}");
    written.push_str(&csv_line(&COLUMNS));
    let mut count = per_day.len();
    for row in per_day {
        let label = projects
            .iter()
            .rev()
            .find(|project| {
                pyval::eq(project.key, row.digest) && same_kind(project.key, row.digest)
            })
            .map_or(&MISSING, |project| project.label);
        let [input, cached, output, reasoning, turns] = row.totals.each_ref().map(str_of);
        written.push_str(&csv_line(&[
            str_of(row.day),
            cell(label),
            input,
            cached,
            output,
            reasoning,
            turns,
            "".into(),
        ]));
    }
    for project in projects {
        if !matches!(project.lifetime, Value::Null) {
            written.push_str(&csv_line(&[
                "".into(),
                cell(project.label),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                str_of(project.lifetime),
            ]));
            count += 1;
        }
    }
    (written, count)
}

fn cell(label: &Value) -> Cow<'_, str> {
    let text = match label {
        Value::Str(text) => text.as_str().unwrap_or_default(),
        _ => "",
    };
    if text.starts_with(FORMULA) {
        format!("'{text}").into()
    } else {
        text.into()
    }
}

fn str_of(value: &Value) -> Cow<'_, str> {
    match value {
        Value::Str(text) => text.as_str().unwrap_or_default().into(),
        Value::Int(number) => number.to_string().into(),
        Value::Float(number) => car_machine::scalar::float_text(*number).into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        _ => "".into(),
    }
}

/// Quotes fields containing a comma, quote or line end, and terminates each row with CRLF.
fn csv_line(fields: &[impl AsRef<str>]) -> String {
    let mut line = String::new();
    for (at, value) in fields.iter().enumerate() {
        let value = value.as_ref();
        if at > 0 {
            line.push(',');
        }
        let quote =
            value.contains([',', '"', '\r', '\n']) || (fields.len() == 1 && value.is_empty());
        if quote {
            line.push('"');
            line.push_str(&value.replace('"', "\"\""));
            line.push('"');
        } else {
            line.push_str(value);
        }
    }
    line.push_str("\r\n");
    line
}

/// A new file at `path` with what `write` puts in it, or none: one that cannot be finished is taken away again. One that
/// is there already is left as it is, and said.
pub(crate) fn whole_or_none(
    path: &std::path::Path,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let mut handle = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let done = write(&mut handle).and_then(|()| handle.sync_all());
    drop(handle);
    if done.is_err() {
        let _ = std::fs::remove_file(path);
    }
    done
}

/// The file written whole or not at all: a new one that cannot be finished is taken away again, and one that is
/// replaced keeps what it had until the new text is on the disk beside it.
pub fn save_whole(path: &std::path::Path, bytes: &[u8], replace: bool) -> std::io::Result<()> {
    let written = |path: &std::path::Path| {
        whole_or_none(path, |handle| std::io::Write::write_all(handle, bytes))
    };
    if !replace || !path.exists() {
        return written(path);
    }
    // a link's own file is the one replaced
    let target = std::fs::canonicalize(path)?;
    // a name of its own, short enough beside any other, and never one that is there already
    let folder = target.parent().unwrap_or(std::path::Path::new("."));
    let mut number = 0;
    let beside = loop {
        let beside = folder.join(format!("car-{}-{number}.tmp", std::process::id()));
        match written(&beside) {
            Ok(()) => break beside,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && number < 1000 => {
                number += 1;
            }
            Err(error) => return Err(error),
        }
    };
    std::fs::rename(&beside, &target).inspect_err(|_| {
        let _ = std::fs::remove_file(&beside);
    })
}

/// `save_csv(runtime, argument)`: advanced-analytics-csv.
pub fn save_csv(runtime: &dyn Context, argument: &Map) -> Result<Value> {
    let days = days_of(runtime, argument.get("days").unwrap_or(&Value::Null));
    let default_replace = Value::Bool(false);
    let replace = argument.get("replace").unwrap_or(&default_replace);
    let (Some(days), Value::Bool(replace)) = (days, replace) else {
        return Ok(refusal(Refusal::InvalidRequest));
    };
    let save_failed = || {
        object(vec![
            ("done", Value::Bool(false)),
            ("refusal", text(ReportRefusal::SaveFailed.as_str())),
        ])
    };
    let path = match at(argument, "path") {
        Value::Str(text) => text.as_str(),
        _ => None,
    };
    let Some(path) = path.filter(|path| {
        !path.is_empty() && !path.contains('\0') && std::path::Path::new(path).is_absolute()
    }) else {
        return Ok(save_failed());
    };
    if !standing(runtime, CAPABILITY)? {
        return Ok(refusal(Refusal::NotOn));
    }
    let Ok((written, rows)) = csv(runtime, days) else {
        return Ok(refusal(Refusal::StateUnavailable));
    };
    let outcome = save_whole(std::path::Path::new(path), written.as_bytes(), *replace);
    match outcome {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Ok(object(vec![
                ("done", Value::Bool(false)),
                ("refusal", text(ReportRefusal::FileExists.as_str())),
            ]));
        }
        Err(_) => return Ok(save_failed()),
    }
    Ok(object(vec![
        ("done", Value::Bool(true)),
        ("refusal", Value::Null),
        ("rows", Value::Int(Int::from(rows as i64))),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE_TABLE: &str = concat!(
        "\u{feff}day,project,input,cached,output,reasoning,turns,lifetime\r\n",
        "2026-12-01,\"'+x,\"\"y\"\"\r\nz\",123,0,-0.0,False,,\r\n",
        "2026-12-02,,0,1,2,3,4,\r\n",
        ",Plain name,,,,,,17\r\n",
        ",\"'\rAvery\",,,,,,True\r\n",
    );

    #[test]
    fn the_whole_table_keeps_the_header_rows_and_every_byte() {
        let half = car_machine::compat::loads(r#""\ud800""#).unwrap();
        let key_a = Value::from("daily-a");
        let key_b = Value::from("daily-b");
        let projects = [
            ProjectRow {
                key: &key_a,
                label: &Value::from("old label"),
                lifetime: &Value::Null,
            },
            ProjectRow {
                key: &key_a,
                label: &Value::from("+x,\"y\"\r\nz"),
                lifetime: &Value::Null,
            },
            ProjectRow {
                key: &key_b,
                label: &half,
                lifetime: &Value::Null,
            },
            ProjectRow {
                key: &Value::Null,
                label: &Value::from("Plain name"),
                lifetime: &17.into(),
            },
            ProjectRow {
                key: &Value::Null,
                label: &Value::from("\rAvery"),
                lifetime: &true.into(),
            },
        ];
        let rows = [
            DailyRow {
                day: &Value::from("2026-12-01"),
                digest: &key_a,
                totals: [
                    123.into(),
                    0.into(),
                    Value::Float(-0.0),
                    false.into(),
                    Value::Object(Map::new()),
                ],
            },
            DailyRow {
                day: &Value::from("2026-12-02"),
                digest: &key_b,
                totals: [0.into(), 1.into(), 2.into(), 3.into(), 4.into()],
            },
        ];
        let (text, count) = table(&rows, &projects);
        assert_eq!((text.as_bytes(), count), (WHOLE_TABLE.as_bytes(), 4));
    }

    #[test]
    fn each_leading_sign_is_escaped_before_csv_quoting() {
        for (label, expected) in [
            ("=x", "'=x\r\n"),
            ("+x", "'+x\r\n"),
            ("-x", "'-x\r\n"),
            ("@x", "'@x\r\n"),
            ("\tx", "'\tx\r\n"),
            ("\rx", "\"'\rx\"\r\n"),
            (" x=1", " x=1\r\n"),
        ] {
            assert_eq!(csv_line(&[cell(&label.into())]), expected);
        }
    }

    /// A disk that fills up is stood in for by a lock on the file: it can be opened and emptied, and not written.
    #[test]
    fn an_export_that_cannot_be_finished_leaves_the_one_before() {
        let folder = std::env::temp_dir().join(format!("car-csv-whole-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let file = folder.join("usage.csv");
        let names = || std::fs::read_dir(&folder).unwrap().count();
        save_whole(&file, b"first", false).unwrap();
        let again = save_whole(&file, b"second", false).unwrap_err();
        assert_eq!(again.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&file).unwrap(), b"first");
        let held = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&file)
            .unwrap();
        held.lock().unwrap();
        let done = save_whole(&file, b"second", true);
        held.unlock().unwrap();
        drop(held);
        let now = std::fs::read(&file).unwrap();
        let expected: &[u8] = if done.is_ok() { b"second" } else { b"first" };
        assert_eq!((now.as_slice(), names()), (expected, 1), "{done:?}");
        save_whole(&file, b"third", true).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"third");
        let mut kept = std::fs::metadata(&file).unwrap().permissions();
        kept.set_readonly(true);
        std::fs::set_permissions(&file, kept.clone()).unwrap();
        assert!(save_whole(&file, b"fourth", true).is_err());
        assert_eq!(
            (std::fs::read(&file).unwrap(), names()),
            (b"third".to_vec(), 1)
        );
        // the longest name a folder takes, and a file of someone else's under the first name tried beside it
        let long = folder.join(format!("{}.csv", "u".repeat(251)));
        let other = folder.join(format!("car-{}-0.tmp", std::process::id()));
        std::fs::write(&other, b"other").unwrap();
        save_whole(&long, b"first", false).unwrap();
        save_whole(&long, b"second", true).unwrap();
        assert_eq!(std::fs::read(&long).unwrap(), b"second");
        assert_eq!(std::fs::read(&other).unwrap(), b"other");
        std::fs::remove_file(&other).unwrap();
        std::fs::remove_file(&long).unwrap();
        #[allow(clippy::permissions_set_readonly_false)]
        kept.set_readonly(false);
        std::fs::set_permissions(&file, kept).unwrap();
        // a file that is not there yet is made whether it was to be replaced or not
        save_whole(&folder.join("new.csv"), b"new", true).unwrap();
        assert_eq!(names(), 2);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
