//! Every cell the self-check reads, as nobody writes it: missing, null, of another kind, empty, huge or refused. The
//! answers were written down before the cells got types (data/odd_selfcheck.txt).
use super::*;

const PLAIN: Cells = Cells {
    layout: "null",
    failures: "[]",
    labels: "[]",
    previous: "",
    ended: None,
};

/// What a row leaves outside: the note, the notices, the failures and the word on the watcher before.
fn outside(cells: Cells) -> String {
    let said = observe(Given(cells), &[100000.]);
    let before = said
        .split("log(")
        .find(|part| part.starts_with("the watcher before"));
    let kept = said
        .split(" previous ")
        .nth(1)
        .and_then(|rest| rest.split(" baseline ").next())
        .unwrap_or(&said);
    let early = said.split(" layout").nth(1).unwrap_or_default();
    let early = early.split(" previous ").next().unwrap_or_default();
    format!("{}{early}|{kept}", before.unwrap_or_default())
}

#[test]
fn every_odd_cell_is_read_as_it_was() {
    let mut said = Vec::new();
    let mut hold = |group: &str, what: &str, cells: Cells| {
        said.push(format!("{group} {what} => {}", outside(cells)));
    };
    for layout in [
        "null",
        "refused",
        "[]",
        "{}",
        r#"{"layout":null,"catalogued":false,"app_version":"2.3.4"}"#,
        r#"{"layout":[1],"catalogued":false,"app_version":"2.3.4"}"#,
        r#"{"layout":{},"catalogued":false,"app_version":"2.3.4"}"#,
        r#"{"layout":{"mains":0,"helpers":-1},"catalogued":false,"app_version":"2.3.4"}"#,
        r#"{"layout":{"mains":null,"helpers":"1"},"catalogued":false,"app_version":"2.3.4"}"#,
        r#"{"layout":{"mains":-100000000000000000000000000000000000000000000,"helpers":0},"catalogued":false,"app_version":"2.3.4"}"#,
        r#"{"layout":{"mains":0,"helpers":100000000000000000000000000000000000000000000},"catalogued":false,"app_version":"2.3.4"}"#,
        r#"{"layout":{"mains":1},"app_version":"2.3.4"}"#,
        r#"{"layout":{"mains":1},"catalogued":null,"app_version":"2.3.4"}"#,
        r#"{"layout":{"mains":1},"catalogued":0,"app_version":"2.3.4"}"#,
        r#"{"layout":{"mains":1},"catalogued":true,"app_version":"2.3.4"}"#,
        r#"{"layout":{"mains":1},"catalogued":false,"engine_version":"9.8.7"}"#,
        r#"{"layout":{"mains":1},"catalogued":false,"app_version":null,"engine_version":"9.8.7"}"#,
        r#"{"layout":{"mains":1},"catalogued":false,"app_version":7,"engine_version":"9.8.7"}"#,
        r#"{"layout":{"mains":1},"catalogued":false,"app_version":"","engine_version":"9.8.7"}"#,
        r#"{"layout":{"mains":1},"catalogued":false,"app_version":"2 3","engine_version":[9]}"#,
        r#"{"unpaired_after_update":true}"#,
        r#"{"unpaired_after_update":true,"updated_from":null}"#,
        r#"{"unpaired_after_update":true,"updated_from":12}"#,
        r#"{"unpaired_after_update":true,"updated_from":""}"#,
        r#"{"unpaired_after_update":true,"updated_from":"0.6.29"}"#,
        r#"{"unpaired_after_update":true,"updated_from":"\ud800 any text"}"#,
        r#"{"unpaired_after_update":1,"updated_from":"0.6.29"}"#,
        r#"{"unpaired_after_update":false,"updated_from":"0.6.29"}"#,
    ] {
        hold("layout", layout, Cells { layout, ..PLAIN });
    }
    let coded = |fields: &str| -> &'static str {
        let row = |code: &str, rest: &str| {
            format!(r#"{{"category":"unknown","shape":{{"form":"tagged","code":"{code}"}}{rest}}}"#)
        };
        let rows: Vec<String> = fields
            .split(';')
            .filter_map(|each| each.split_once('@'))
            .map(|(code, at)| match at {
                "" => row(code, ""),
                at => row(code, &format!(r#","completed_at":{at}"#)),
            })
            .collect();
        Box::leak(format!("[{}]", rows.join(",")).into_boxed_str())
    };
    for failures in [
        "refused",
        "[null,1,[],{}]",
        r#"[{"category":"unknown","shape":null}]"#,
        r#"[{"category":7,"shape":{"form":"tagged","code":"BrandNewThing"}}]"#,
        r#"[{"shape":{"form":"tagged","code":"BrandNewThing"}}]"#,
        r#"[{"category":"unknown","shape":{"form":"tagged","code":5}}]"#,
    ] {
        hold("failures", failures, Cells { failures, ..PLAIN });
    }
    for each in [
        "NewA@",
        "NewA@null",
        "NewA@0;NewB@",
        "NewB@0;NewA@null",
        "NewA@5;NewB@5.0",
        "NewB@5.0;NewA@5",
        "NewA@5;NewB@4.999;NewB@4",
        "NewA@true;NewB@1",
        "NewA@false;NewB@-1",
        "NewA@-1;NewB@null",
        "NewA@\"9\";NewB@10",
        "NewB@10;NewA@\"9\"",
        "NewA@\"9\";NewB@\"10\"",
        "NewA@[2];NewB@[10]",
        "NewA@[];NewB@{}",
        "NewA@{\"a\":1};NewB@5",
        "NewA@{\"a\":1};NewB@{\"a\":1}",
        "NewA@9007199254740993;NewB@9007199254740992.0",
        "NewA@100000000000000000000000000000000000000000000;NewB@1e300",
        "NewA@3;NewB@2;NewA@1",
    ] {
        let failures = coded(each);
        hold("codes", each, Cells { failures, ..PLAIN });
    }
    for labels in [
        "refused",
        "[null,1,[],{}]",
        r#"[{"reason":"other_kind"}]"#,
        r#"[{"reason":"other_kind","kind":null,"completed_at":1}]"#,
        r#"[{"reason":"other_kind","kind":"thread_source","completed_at":1}]"#,
        r#"[{"reason":"other_kind","kind":"thread_source user","completed_at":1}]"#,
        r#"[{"reason":null,"kind":"thread_source newest","completed_at":1}]"#,
        r#"[{"reason":"other_kind","kind":"thread_source newest"}]"#,
        r#"[{"reason":"other_kind","kind":"thread_source newest","completed_at":null}]"#,
        r#"[{"reason":"other_kind","kind":"thread_source newest","completed_at":"77"},{"reason":"other_kind","kind":"originator older","completed_at":5}]"#,
        r#"[{"reason":"other_kind","kind":"originator newest","completed_at":true,"thread_id":7}]"#,
        r#"[{"reason":"other_kind","kind":"originator newest","completed_at":9,"thread_id":"t1","history_outdated":null}]"#,
        r#"[{"reason":"other_kind","kind":"originator newest","completed_at":9,"thread_id":"t1","changed_history":true}]"#,
        r#"[{"reason":"other_kind","kind":"originator newest","completed_at":9,"thread_id":"t1","changed_history":false}]"#,
        r#"[{"reason":"other_kind","kind":"originator newest","completed_at":9,"thread_id":"t1","changed_history":1}]"#,
        r#"[{"reason":"other_kind","kind":"originator newest","completed_at":9,"thread_id":"t1","changed_history":true,"history_outdated":true},{"reason":"other_kind","kind":"originator newest","completed_at":9,"thread_id":"t2"}]"#,
        r#"[{"reason":"another","kind":"originator newest","completed_at":10,"thread_id":"t1","history_outdated":true},{"reason":"other_kind","kind":"originator newest","completed_at":9,"thread_id":"t2"}]"#,
        r#"[{"reason":"other_kind","kind":"originator newest","completed_at":9,"thread_id":"t1"},{"reason":"other_kind","kind":"originator newest","completed_at":8,"thread_id":"t1"},{"reason":"other_kind","kind":"originator newest","completed_at":8,"thread_id":"t2"}]"#,
        r#"[{"reason":"other_kind","kind":"originator newest","completed_at":100000000000000000000000000000000000000000000}]"#,
    ] {
        hold("labels", labels, Cells { labels, ..PLAIN });
    }
    // The version a label was seen on, where only the layout says one.
    for layout in [
        r#"{"engine_version":"26.1.2"}"#,
        r#"{"engine_version":26}"#,
        r#"{"engine_version":"not a version"}"#,
    ] {
        let labels = r#"[{"reason":"other_kind","kind":"originator newest","completed_at":9}]"#;
        hold(
            "engine",
            layout,
            Cells {
                layout,
                labels,
                ..PLAIN
            },
        );
    }
    for wait in [
        "null",
        "[]",
        "{}",
        r#"{"told":null,"success":null}"#,
        r#"{"told":"0123456789abcdef0123456789abcdef","success":5.0}"#,
        r#"{"told":["0123456789abcdef0123456789abcdef",7,null,"short","0123456789ABCDEF0123456789ABCDEF","0123456789abcdefg123456789abcdef"],"success":5.0}"#,
        r#"{"told":["0123456789abcdef0123456789abcdef"],"success":5}"#,
        r#"{"told":["0123456789abcdef0123456789abcdef"],"success":-1.0}"#,
        r#"{"told":["0123456789abcdef0123456789abcdef"],"success":1e999}"#,
        r#"{"told":["0123456789abcdef0123456789abcdef"]}"#,
        r#"{"cause":"stale_database","count":1,"since":5,"looks":2,"ready":true,"success":5.0}"#,
        r#"{"cause":"stale_database","count":"1","since":5.0,"looks":null,"ready":1,"success":5.0}"#,
        r#"{"cause":["stale_database"],"count":0,"success":0.0}"#,
    ] {
        let previous: &'static str = Box::leak(
            format!(r#"{{"format":"codex-auto-resume/selfcheck/1","all_wait":{wait}}}"#)
                .into_boxed_str(),
        );
        hold("wait", wait, Cells { previous, ..PLAIN });
    }
    for (how, when) in [
        ("null", "null"),
        (r#""clean""#, "5.0"),
        (r#""unexpected""#, "5.5"),
        (r#""unexpected""#, "7"),
        (r#""unexpected""#, "null"),
        (r#"["unexpected"]"#, "5.5"),
    ] {
        hold(
            "ended",
            &format!("{how} {when}"),
            Cells {
                ended: Some((how, when)),
                ..PLAIN
            },
        );
    }
    written::hold(
        "odd-selfcheck",
        &said,
        include_str!("../data/odd_selfcheck.txt"),
    );
}
