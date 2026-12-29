//! Evidence collected for a single engine version, in report order.

use super::*;

pub(in crate::ownreport) fn object<'a>(pairs: impl IntoIterator<Item = (&'a str, Value)>) -> Value {
    Value::Object(
        pairs
            .into_iter()
            .map(|(name, value)| (Str::from(name), value))
            .collect(),
    )
}

pub(in crate::ownreport) fn optional<T>(value: Option<T>) -> Value
where
    Value: From<T>,
{
    value.map_or(Value::Null, Value::from)
}

struct LocalChecks {
    reports: i64,
    first: Option<String>,
    last: Option<String>,
    covers: Vec<&'static str>,
}

#[derive(Clone, Copy)]
pub struct ProgressCounts([i64; 4]);

impl ProgressCounts {
    pub fn new(counts: [i64; 4]) -> Self {
        Self(counts)
    }

    pub fn into_fields(self) -> Map {
        PROGRESS
            .iter()
            .zip(self.0)
            .map(|(&name, many)| (Str::from(name), many.into()))
            .collect()
    }
}

enum Progress<'a> {
    Counts(ProgressCounts),
    Supplied(&'a Map),
}

impl Progress<'_> {
    fn fields(&self) -> Map {
        match self {
            Self::Counts(counts) => counts.into_fields(),
            Self::Supplied(fields) => (*fields).clone(),
        }
    }
}

struct Record<'a> {
    detected: Option<String>,
    delivered: Option<String>,
    outcome: Option<String>,
    category: Option<&'static str>,
    state: Option<&'static str>,
    reason: Option<&'static str>,
    turn_status: Option<&'static str>,
    gates_passed: i64,
    progress: Option<Progress<'a>>,
}

struct Capability {
    confirmed: i64,
    missed: i64,
    last_confirmed: Option<String>,
    level: Option<&'static str>,
}

pub struct ReportBody<'a> {
    verdict: &'static str,
    local: LocalChecks,
    records: Vec<Record<'a>>,
    capabilities: Vec<(&'static str, Capability)>,
}

impl ReportBody<'_> {
    pub fn verdict(&self) -> &'static str {
        self.verdict
    }

    pub fn record_count(&self) -> usize {
        self.records.len()
    }

    pub fn to_value(&self, version: &str) -> Value {
        let [checks, records, capabilities] = self.sections();
        object([
            ("codex_version", version.into()),
            ("verdict", self.verdict.into()),
            ("local_checks", checks),
            ("records", records),
            ("capabilities", capabilities),
        ])
    }

    /// The three evidence sections in their document order.
    pub fn sections(&self) -> [Value; 3] {
        let local = &self.local;
        [
            object([
                ("reports", local.reports.into()),
                ("first", optional(local.first.as_deref())),
                ("last", optional(local.last.as_deref())),
                (
                    "covers",
                    Value::Array(local.covers.iter().copied().map(Into::into).collect()),
                ),
            ]),
            Value::Array(
                self.records
                    .iter()
                    .map(|record| {
                        object([
                            ("detected_at", optional(record.detected.as_deref())),
                            ("delivered_at", optional(record.delivered.as_deref())),
                            ("outcome_at", optional(record.outcome.as_deref())),
                            ("category", optional(record.category)),
                            ("state", optional(record.state)),
                            ("reason", optional(record.reason)),
                            ("turn_status", optional(record.turn_status)),
                            ("gates_passed", record.gates_passed.into()),
                            (
                                "progress_items",
                                record.progress.as_ref().map_or(Value::Null, |progress| {
                                    Value::Object(progress.fields())
                                }),
                            ),
                        ])
                    })
                    .collect(),
            ),
            object(self.capabilities.iter().map(|(name, entry)| {
                (
                    *name,
                    object([
                        ("confirmed", entry.confirmed.into()),
                        ("missed", entry.missed.into()),
                        ("last_confirmed", optional(entry.last_confirmed.as_deref())),
                        ("level", optional(entry.level)),
                    ]),
                )
            })),
        ]
    }
}

/// The evidence body for one engine version, with a progress entry for each record.
pub fn report_body(
    version: &str,
    rows: &[Row],
    lines: &[(f64, String)],
    watcher: Option<&Value>,
    progress: impl IntoIterator<Item = Option<ProgressCounts>>,
) -> Result<ReportBody<'static>, &'static str> {
    collect_body(
        version,
        rows,
        lines,
        watcher,
        progress
            .into_iter()
            .map(|counts| counts.map(Progress::Counts)),
    )
}

fn collect_body<'a>(
    version: &str,
    rows: &[Row],
    lines: &[(f64, String)],
    watcher: Option<&Value>,
    progress: impl IntoIterator<Item = Option<Progress<'a>>>,
) -> Result<ReportBody<'a>, &'static str> {
    let reports: Vec<&(f64, String)> = lines
        .iter()
        .filter(|(_, text)| passes_checks(text, version))
        .collect();
    let mut checked: Vec<&str> = if reports.is_empty() {
        Vec::new()
    } else {
        SEND_GATE.to_vec()
    };
    if let Some(Value::Object(capabilities)) = watcher {
        for (name, capability) in capabilities {
            let Some(name) = name.as_str() else { continue };
            let Some(known) = EXERCISED.iter().find(|each| **each == name) else {
                continue;
            };
            if let Value::Object(entry) = capability
                && entry
                    .get("reason")
                    .and_then(pyval::text)
                    .is_some_and(|reason| LOCAL_PASS_REASONS.contains(&reason))
                && !checked.contains(known)
            {
                checked.push(known);
            }
        }
    }
    struct Entry {
        confirmed: i64,
        missed: i64,
        last: Option<f64>,
        level: Option<&'static str>,
    }
    let mut capabilities: Vec<(&str, Entry)> = Vec::new();
    for name in EXERCISED {
        let verdicts: Vec<Option<bool>> = rows.iter().map(|row| exercised(name, row)).collect();
        let last = rows
            .iter()
            .zip(&verdicts)
            .filter(|(_, verdict)| **verdict == Some(true))
            .filter_map(|(row, _)| {
                moment(col(row, "outcome_at")).or_else(|| moment(col(row, "detected_at")))
            })
            .fold(None, |best: Option<f64>, x| {
                Some(best.map_or(x, |b| b.max(x)))
            });
        capabilities.push((
            name,
            Entry {
                confirmed: verdicts.iter().filter(|v| **v == Some(true)).count() as i64,
                missed: verdicts.iter().filter(|v| **v == Some(false)).count() as i64,
                last,
                level: None,
            },
        ));
    }
    let seen = rows
        .iter()
        .any(|row| delivered(row) && state_in(row, &outcomes()));
    for (name, entry) in capabilities.iter_mut() {
        entry.level = if seen && entry.confirmed > 0 && entry.missed == 0 {
            Some(VERIFIED)
        } else if checked.contains(name) {
            Some(CHECKED)
        } else {
            None
        };
    }
    let gate_verified = SEND_GATE.iter().all(|gate| {
        capabilities
            .iter()
            .any(|(name, entry)| name == gate && entry.level == Some(VERIFIED))
    });
    if seen && !gate_verified {
        for (name, entry) in capabilities.iter_mut() {
            if entry.level == Some(VERIFIED) {
                entry.level = checked.contains(name).then_some(CHECKED);
            }
        }
    }
    let verdict = if capabilities
        .iter()
        .any(|(_, entry)| entry.level == Some(VERIFIED))
    {
        "PASS"
    } else if capabilities.iter().all(|(_, entry)| entry.level.is_none()) {
        "NONE"
    } else {
        "CHECKED"
    };
    checked.sort_unstable();
    let local = LocalChecks {
        reports: reports.len() as i64,
        first: reports.first().map(|each| iso(each.0)).transpose()?,
        last: reports.last().map(|each| iso(each.0)).transpose()?,
        covers: checked,
    };
    let (categories, states, reasons, turns) = (categories(), states(), reasons(), turn_statuses());
    let mut records = Vec::new();
    for (row, counts) in rows.iter().zip(progress) {
        let passed = gate_vector(row)
            .values()
            .filter(|gate| {
                matches!(gate, Value::Array(items) if items.first().is_some_and(|first| pyval::is(first, PASS)))
            })
            .count() as i64;
        records.push(Record {
            detected: moment(col(row, "detected_at")).map(iso).transpose()?,
            delivered: moment(col(row, "resumed_at")).map(iso).transpose()?,
            outcome: moment(col(row, "outcome_at")).map(iso).transpose()?,
            category: known(col(row, "category"), &categories),
            state: known(col(row, "state"), &states),
            reason: known(col(row, "last_error"), &reasons),
            turn_status: known(col(row, "recovery_turn_status"), &turns),
            gates_passed: passed,
            progress: counts,
        });
    }
    capabilities.sort_by_key(|(name, _)| *name);
    let capabilities = capabilities
        .into_iter()
        .map(|(name, entry)| {
            Ok((
                name,
                Capability {
                    confirmed: entry.confirmed,
                    missed: entry.missed,
                    last_confirmed: entry
                        .last
                        .filter(|last| *last != 0.0)
                        .map(iso)
                        .transpose()?,
                    level: entry.level,
                },
            ))
        })
        .collect::<Result<_, _>>()?;
    Ok(ReportBody {
        verdict,
        local,
        records,
        capabilities,
    })
}

pub fn body(
    version: &str,
    rows: &[Row],
    lines: &[(f64, String)],
    watcher: Option<&Value>,
    progress: &[Option<Map>],
) -> Result<Value, &'static str> {
    Ok(collect_body(
        version,
        rows,
        lines,
        watcher,
        progress
            .iter()
            .map(|fields| fields.as_ref().map(Progress::Supplied)),
    )?
    .to_value(version))
}

// ------------------------------------------------------------------------------ how a report counts
/// `graded(records)`.
pub fn graded(records: &[Value]) -> Value {
    grade(
        records
            .iter()
            .filter(|record| pyval::get(record, "delivered_at").is_ok_and(pyval::truthy))
            .filter_map(|record| pyval::get(record, "state").ok().and_then(pyval::text)),
    )
}

impl ReportBody<'_> {
    pub(in crate::ownreport) fn graded(&self) -> Value {
        grade(
            self.records
                .iter()
                .filter_map(|record| record.delivered.as_ref().and(record.state)),
        )
    }
}

fn grade<'a>(states: impl IntoIterator<Item = &'a str>) -> Value {
    let mut worked = false;
    let mut failed = false;
    for state in states {
        worked |= state == "recovered";
        failed |= matches!(
            state,
            "recovery_turn_failed" | "failed" | "terminal_failure"
        );
    }
    object([
        ("worked", worked.into()),
        ("failed", failed.into()),
        ("neither", (!(worked || failed)).into()),
        ("both", (worked && failed).into()),
    ])
}
