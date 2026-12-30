//! The product's Cloud switch. Compatibility with historical Cloud measurements
//! establishes neither a failure signature nor delivery evidence.
use car_machine::hash::{hex, sha256};
use car_policy::plug::Point;

use crate::registry::{CORE_DAILY_CAP, CapabilityDef, Ceilings, GLOBAL_HOURLY, owned};
use crate::vocabulary::{CapabilityKind, Measurement};

pub const ID: &str = "cloud_continue";
pub const REVISION: i64 = 1;

/// What every other start of Codex by this product is given with `-c`, and what the Cloud commands refuse: any one of
/// these ends `codex ... --cloud` before it looks at a conversation. The switch's own words have to say so.
pub const NOT_CARRIED: [&str; 6] = [
    "analytics.enabled=false",
    "otel.exporter=\"none\"",
    "otel.trace_exporter=\"none\"",
    "otel.metrics_exporter=\"none\"",
    "otel.log_user_prompt=false",
    "chatgpt_base_url=\"https://chatgpt.com/backend-api/\"",
];
/// The one protection that does not go through the command line. It stands in for none of the six.
pub const KEPT_BY_ENVIRONMENT: (&str, &str) = ("OTEL_SDK_DISABLED", "true");

pub fn definition() -> CapabilityDef {
    CapabilityDef {
        id: ID.into(),
        kind: CapabilityKind::Route,
        points: vec![Point::Tick],
        revision: REVISION,
        departs_from: owned(&[
            "A2", "A4", "A10", "A11", "A13", "A14", "A15", "A18", "A9", "A17", "B3", "B4", "B7",
            "B8", "B10", "B13", "C4", "C9", "C10", "F6", "F8", "H4", "H6",
        ]),
        compat: Some(ID.into()),
        ceilings: Some(Ceilings {
            per_day: GLOBAL_HOURLY * 24,
            per_conversation: CORE_DAILY_CAP,
        }),
        journal_prefix: "cloud".into(),
        codes: owned(&[
            "coverage_limited",
            "limit_seen",
            "reset_known",
            "checking",
            "claimed",
            "launching",
            "sent",
            "seen_answered",
            "done",
            "failed_after_send",
            "submission_unknown",
            "outcome_unverified",
            "given_up",
        ]),
        measurements: vec![Measurement::Mcloud],
        options: vec![],
        rules_editor: false,
        samples: false,
        resends: false,
        requires: vec![],
        wordings: vec![],
        narrowed_by: vec![],
        sends: Some(true),
    }
}

/// An opaque binding. Only an independent viewer and workspace proof may supply
/// these two identifiers. An address or account type cannot establish either.
#[derive(Debug, PartialEq, Eq)]
pub struct Scope(String);

impl Scope {
    pub fn new(viewer: &str, workspace: &str) -> Option<Self> {
        if ![viewer, workspace].iter().all(|s| {
            (1..=256).contains(&s.len())
                && !matches!(*s, "chatgpt" | "apikey")
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        }) {
            return None;
        }
        // Length-independent framing. Neither identifier can contain a zero byte.
        let data = [
            b"cloud-scope-v1\0".as_slice(),
            viewer.as_bytes(),
            b"\0",
            workspace.as_bytes(),
        ]
        .concat();
        Some(Self(hex(&sha256(&data))))
    }
    pub fn digest(&self) -> &str {
        &self.0
    }
}
