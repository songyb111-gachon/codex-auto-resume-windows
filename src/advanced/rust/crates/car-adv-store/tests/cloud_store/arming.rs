use car_adv_machine::vocabulary::{AutoResult, Measurement, OptionKey};
use car_adv_policy::{
    arming::{Arming, Lent, Memo},
    measured::Table,
    policy,
    seam::{Edges, KeepRequest, Unavailable},
    statement::Catalogs,
};
use car_machine::json::{Value, from_str};
use car_policy::plug::Point;
use std::collections::BTreeMap;

struct Offline;
impl Edges for Offline {
    fn default_view(&self) -> Result<Value, Unavailable> {
        Err(Unavailable)
    }
    fn default_live_view(&self) -> Result<Value, Unavailable> {
        Err(Unavailable)
    }
    fn table_for(&self, _: Option<&str>) -> Result<Table, Unavailable> {
        Err(Unavailable)
    }
    fn checked_for(
        &self,
        _: Option<&str>,
    ) -> Result<BTreeMap<Measurement, AutoResult>, Unavailable> {
        Err(Unavailable)
    }
    fn sending_points(&self) -> Vec<Point> {
        vec![Point::Tick]
    }
    fn hook_follow(&self, _: bool) {
        unreachable!()
    }
    fn power_tasks_follow(&self, _: bool) {
        unreachable!()
    }
    fn account_forget(&self) {
        unreachable!()
    }
    fn usage_touched(&self, _: OptionKey) -> Vec<i64> {
        unreachable!()
    }
    fn usage_order_problem(
        &self,
        _: &BTreeMap<String, BTreeMap<OptionKey, i64>>,
        _: &[i64],
    ) -> (Option<String>, Option<String>) {
        unreachable!()
    }
    fn usage_previews(&self, _: f64) -> Vec<(i64, Option<String>)> {
        unreachable!()
    }
    fn wording_problem(&self, _: &Value) -> Option<String> {
        unreachable!()
    }
    fn wording_limit(&self) -> i64 {
        unreachable!()
    }
    fn wording_placeholders(&self) -> Vec<String> {
        unreachable!()
    }
}

#[test]
fn hidden_cloud_refuses_arming() {
    let home = super::Home::new("policy");
    let state = home.open();
    let catalogs = Catalogs::new(&home.0, Box::new(|| "en".into()));
    let memo = Memo::default();
    let lent = Lent {
        view: None,
        live: None,
        policy: &|| Ok(policy::none()),
        clock: &|| super::AT as f64,
        measured: None,
    };
    let arming = Arming::over(&state, &Offline, &state.registry, &catalogs, lent, &memo);
    let arm = car_adv_policy::seam::ArmRequest {
        capability: Value::lit("cloud_continue"),
        state: Value::lit("armed"),
        revision: 1.into(),
        generation: 0.into(),
        acknowledged_version: Value::Null,
        warnings: Value::Array(vec![]),
        also: Value::Null,
        keep_on: true.into(),
        actor: Value::lit("dashboard"),
    };
    assert_eq!(
        arming.arm(&arm).unwrap().unwrap(),
        from_str(r#"{"done":false,"refusal":"unknown_capability","warnings":[],"generation":0}"#)
            .unwrap()
    );
    assert!(!state.exists());
}

#[test]
fn forged_send_again_even_with_both_confirmations() {
    let home = super::Home::new("send-again");
    let state = home.offered();
    let catalogs = Catalogs::new(&home.0, Box::new(|| "en".into()));
    let memo = Memo::default();
    let lent = Lent {
        view: None,
        live: None,
        policy: &|| Ok(policy::none()),
        clock: &|| super::AT as f64,
        measured: None,
    };
    let arming = Arming::over(&state, &Offline, &state.registry, &catalogs, lent, &memo);
    let request = KeepRequest {
        capability: Value::lit("cloud_continue"),
        keep_on: true.into(),
        send_again: true.into(),
        generation: Value::Null,
        confirmed: from_str(r#"["keep_on","send_again"]"#).unwrap(),
        actor: Value::lit("dashboard"),
    };
    assert_eq!(
        arming.set_keep_on(&request).unwrap(),
        from_str(r#"{"done":false,"refusal":"invalid_request","generation":0}"#).unwrap()
    );
    assert!(
        state
            .set_keep_on(
                &request.capability,
                &request.keep_on,
                &request.send_again,
                &request.actor,
                &request.generation,
                &Value::from(super::AT)
            )
            .is_err()
    );
    assert!(!state.exists());
}
