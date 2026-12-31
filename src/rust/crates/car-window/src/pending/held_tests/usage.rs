use super::*;

#[test]
fn past_resets_leave_the_reading_and_future_reset_in_both_windows() {
    use car_surface::popup::model::{Ctx, view_model};
    let mut d = data("pending");
    d.now = 1800000000.;
    let ctx = Ctx {
        current: "en",
        clock: &car_platform::localclock::Crt,
    };
    let words = Words {
        locale: "en",
        data: &d,
    };
    for (first, count) in [(1800000060, 2), (1800000000, 1), (1799999940, 1)] {
        let reading = map(&format!(
            r#"{{"read_at":1799996400,"windows":[{{"window_minutes":300,"used_percent":10,"reset_at":{first}}},{{"window_minutes":10080,"used_percent":30,"reset_at":1800086400}}]}}"#
        ));
        let mut status = map(r#"{"enabled":true}"#);
        let mut watcher = map("{}");
        watcher.insert(
            json::Str::new("usage"),
            json::Value::Object(reading.clone()),
        );
        status.insert(json::Str::new("watcher"), json::Value::Object(watcher));
        let vm = view_model(
            &ctx,
            Some(&[]),
            &json::Value::Object(status),
            &map("{}"),
            &d.now.into(),
            json::Value::Null,
            json::Value::Null,
        )
        .unwrap();
        let popup = text(&vm, "usage_note").unwrap();
        let dashboard = words.usage(&reading).unwrap();
        for line in [popup, dashboard.as_str()] {
            assert!(
                line.contains("90%") && line.contains("70%") && line.contains("70% left, resets"),
                "{line}"
            );
        }
        assert_eq!(
            [
                popup.matches("resets").count(),
                dashboard.matches("resets").count()
            ],
            [count, count],
            "expired reset"
        );
    }
}
