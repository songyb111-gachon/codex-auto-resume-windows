use super::*;
use crate::{Facts, Flow};

#[test]
fn only_a_visible_question_supplies_an_answer() {
    let dir = unpacked();
    for (record, shown) in [
        ("standard running off 1.2.0", false),
        ("standard running on 1.1.0", false),
        ("advanced running on 1.2.0", false),
        ("first running-set-new off ", true),
        ("first-advanced running on ", true),
    ] {
        let flow = Flow::setup(
            Facts {
                interrupted: Some(record.into()),
                version: "1.2.0".into(),
                ..Default::default()
            },
            &[],
        );
        let mut hear = |_| {};
        let mut out = Output::answered(&flow, &mut hear);
        let code = install_with(
            &dir.path,
            &flow.switches(&[]),
            &mut out,
            &dir.path,
            &mut silence,
            &mut |plan, _, _| {
                let env = plan.env().unwrap();
                assert!(env.contains(&(VARIABLE.into(), "1".into())));
                assert_eq!(
                    env.contains(&(ANSWERED.into(), "1".into())),
                    shown,
                    "{record}"
                );
                Ok(0)
            },
        );
        assert_eq!(code, 0);
    }
}
