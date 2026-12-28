//! Include the kinds added after the Python tag as well as the tag's own notifications.
use car_machine::json::{Value, from_str};
use car_surface::{notifier, notify, seam::ToastSink, speech::Speech};
use std::time::Duration;

struct Expected(String, bool);

impl ToastSink for Expected {
    fn show(&self, xml: &str, id: &str, quiet: bool, timeout: Duration) -> bool {
        assert_eq!(xml.as_bytes(), self.0.as_bytes());
        assert_eq!(id, "CodexAutoResume.Watcher");
        assert_eq!(quiet, self.1);
        assert_eq!(timeout, Duration::from_secs(20));
        true
    }
}

#[test]
fn every_notice_passes_the_old_xml_and_history_flag_in_every_language() {
    let detail = from_str(
        r#"{
        "thread_id":"0a1b2c3d-3d4e-7f80-9a0b-1c2d3e4f5a6b",
        "interruption_id":"1111111111111111111111111111111111111111111111111111111111111111",
        "until":1800000000,"action":"sleep","nonce":"0123456789abcdef","version":"1.2.3",
        "minutes":30,"percent":40,"used":300,"limit":256,"slept":60,"count":3,
        "cause":"app_server_unmatched","since":1,"now":1801,
        "kind":"thread_source","word":"brand_new","engine":"0.160.2","pointer":false,
        "content":{"title":"A < B","body":"&","button":"Open","uri":"x:y"}
    }"#,
    )
    .unwrap();
    for locale in car_words::l10n::LOCALES {
        let speech = Speech::new(locale, &car_platform::localclock::Crt);
        for (kind, _) in notifier::statuses()
            .into_iter()
            .chain(notifier::BETA_STATUS)
        {
            let stay = Value::Array(vec![kind.into()]);
            let mut data = detail.clone();
            let Value::Object(fields) = &mut data else {
                unreachable!()
            };
            let event = match kind {
                "demo" => continue, // Card only.
                "resumed" | "unknown" | "failed" => {
                    fields.insert(
                        "state".into(),
                        if kind == "unknown" {
                            "submission_unknown"
                        } else {
                            kind
                        }
                        .into(),
                    );
                    "result"
                }
                _ if kind.starts_with("near_limit_") => {
                    fields.insert("kind".into(), kind["near_limit_".len()..].into());
                    "near_limit"
                }
                _ => kind,
            };
            let notice = if kind == "cancelled" {
                notifier::build_cancelled(&speech, &fields["thread_id"], &stay).unwrap()
            } else {
                notifier::build(
                    &speech,
                    &event.into(),
                    &data,
                    &Value::Null,
                    true,
                    "page",
                    &stay,
                )
                .unwrap_or_else(|e| panic!("{locale} {kind}: {e}"))
                .unwrap()
            };
            assert_eq!(notice.kind, kind);
            let content = notice.toast_content().unwrap();
            let get = |key: &str| content.get(key).cloned().unwrap_or(Value::Null);
            let list = |key: &str| content.get(key).cloned().unwrap_or(Value::Array(vec![]));
            for quiet in [false, true] {
                let options = notify::Toast {
                    button: get("button"),
                    uri: get("uri"),
                    extra: list("extra"),
                    more: list("more"),
                    sound: get("sound"),
                    launch: get("launch"),
                    stays: get("stays"),
                    silent: Value::Bool(quiet),
                };
                let old = notify::toast_xml(&get("title"), &get("body"), &options).unwrap();
                assert!(notify::show_content(&Expected(old, quiet), &content, quiet).unwrap());
            }
        }
    }
}
