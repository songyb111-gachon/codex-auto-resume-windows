//! What the measurement program's role words come to. Nothing is started.

use car_adv_codex::codex::wmi_escape::{
    HEARTBEAT_ROLE, HELPER_ROLE, PythonRole, Raised, python_role,
};

#[test]
fn a_role_without_all_its_words_is_out_of_bounds() {
    for (role, wanted) in [(HELPER_ROLE, 3), (HEARTBEAT_ROLE, 1)] {
        let short = python_role(&role.into(), wanted - 1);
        assert_eq!(short, Err(Raised("IndexError")));
        assert!(python_role(&role.into(), wanted).is_ok());
    }
    assert_eq!(python_role(&"other".into(), 0), Ok(PythonRole::Nothing));
}
