//! The word that lets a report go stands for the file and the writes it was typed under.
use super::*;
use car_ui::edit::{Kind, TextField};

fn job(f: &mut Features, command: Key, end: &str) {
    reply(f, command, map(r#"{"done":true,"job":"1"}"#));
    let mut out = vec![];
    f.poll_report(1., &mut out);
    f.poll_report(2., &mut out);
    one(out, "advanced-report-job", false);
    reply(f, "advanced-report-job", map(end));
}
fn build(f: &mut Features, sha: &str) {
    send(f, Message::Press("report.write"));
    let end = format!(r#"{{"status":"built","sha256":"{sha}"}}"#);
    job(f, "advanced-report-build", &end);
}
fn check(f: &mut Features, name: &str) {
    send(f, Message::Press("report.check"));
    let end = format!(r#"{{"status":"checked","writes":[{{"kind":"file","name":"{name}"}}]}}"#);
    job(f, "advanced-report-check", &end);
}
fn type_it(f: &mut Features) {
    let mut e = f.fields.field("report.word", "", Kind::Line, 64, "");
    e.load("send");
    f.fields.changed("report.word", e);
    assert!(f.send_ready());
}
#[test]
fn a_word_typed_under_one_report_does_not_send_another() {
    let mut f = Features::default();
    f.c.adopt(map(
        r#"{"done":true,"capabilities":[{"id":"compat_report","state":"armed","kind":"action"}]}"#,
    ));
    build(&mut f, "one");
    check(&mut f, "one");
    type_it(&mut f);
    build(&mut f, "two");
    check(&mut f, "two");
    assert_eq!(f.fields.value("report.word"), "");
    assert!(!f.send_ready());
    assert!(send(&mut f, Message::Press("report.send")).is_empty());
    // Checked once more, it is the same file and the same writes: the word stands.
    type_it(&mut f);
    check(&mut f, "two");
    assert!(f.send_ready());
    // Now it would write something else.
    check(&mut f, "three");
    assert!(!f.send_ready());
}
