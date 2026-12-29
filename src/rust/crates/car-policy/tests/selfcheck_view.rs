use car_machine::json::{self, Options, Value};
use car_policy::classify::selfcheck::self_check;

fn note(fields: &str) -> Value {
    json::from_str(&format!(r#"{{"format":"codex-auto-resume/selfcheck/1",{fields}}}"#)).unwrap()
}

fn show(input: &Value, start: &Value) -> String {
    let shown = self_check(input, start).unwrap();
    json::to_string(&shown, &Options::wire().separators(",", ":")).unwrap()
}

#[test]
fn old_and_extended_notes_keep_only_the_public_fields_in_order() {
    let old = note(r#""started_at":1,"blocked":"recovery_blocked:locks_unread","unknown_error":{"count":999999,"code":"UnknownTag","extra":7},"layout_untested":"2","updated_from":"1""#);
    let base = r#"{"blocked":"recovery_blocked:locks_unread","unknown_error":{"code":"UnknownTag","count":999999},"layout_untested":"2","updated_from":"1"}"#;
    assert_eq!(show(&old,&1.into()),base);
    let extended = note(r#""started_at":true,"unknown_label":{"kind":"originator","word":"abc-1","count":1,"engine":{},"pointer":1},"all_wait":{"cause":"offline","ready":true,"count":0,"since":253402300799,"told":[1]},"warning_receipts":["private"],"future":true"#);
    assert_eq!(show(&extended,&1.into()),r#"{"blocked":null,"unknown_error":null,"layout_untested":null,"updated_from":null,"unknown_label":{"kind":"originator","word":"abc-1","count":1,"engine":null,"pointer":false},"all_wait":{"cause":"offline","count":0,"since":253402300799}}"#);
    assert_eq!(show(&extended,&true.into()),"null");
    assert_eq!(show(&extended,&2.into()),"null");
    let invalid = note(r#""started_at":0,"unknown_label":{"kind":"other","word":"w","count":1},"unknown_error":{"code":"Bad","count":1000000},"all_wait":{"cause":"offline","ready":1,"count":0,"since":0},"blocked":{},"layout_untested":"-1","updated_from":[] "#);
    assert_eq!(show(&invalid,&0.into()),"null");
}

#[test]
fn start_conversion_is_lazy_and_preserves_the_original_numeric_comparison() {
    let huge = json::from_str(&"9".repeat(400)).unwrap();
    for invalid in [note(r#""started_at":[]"#),json::from_str(r#"{"format":"future","started_at":1}"#).unwrap()] {
        assert_eq!(show(&invalid,&huge),"null");
    }
    let rounded = note(r#""started_at":9007199254740992,"updated_from":"abc""#);
    let beyond = Value::from(9007199254740993_i64);
    assert_eq!(self_check(&rounded,&huge),Err("OverflowError"));
    assert_eq!(show(&rounded,&beyond),r#"{"blocked":null,"unknown_error":null,"layout_untested":null,"updated_from":"abc"}"#);
    assert_eq!(show(&note(r#""started_at":9007199254740993,"updated_from":"abc""#),&beyond),"null");
}
