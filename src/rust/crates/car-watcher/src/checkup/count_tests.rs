#[test]
fn one_conversation_in_each_checkup_count() {
    let result =
        car_machine::compat::loads(r#"{"left_out":{"conversations":1,"unchecked":1}}"#).unwrap();
    let lines = super::lines(&result, 0., "en");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("Older conversations not shown: 1 (only the newest"))
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("Conversations not checked in time: 1."))
    );
}
