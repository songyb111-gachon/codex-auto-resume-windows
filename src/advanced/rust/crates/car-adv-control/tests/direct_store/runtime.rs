use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Weak};

use car_adv_control::control::{
    context::{Context, Live, Made, Owner, Window},
    fleet, powertasks,
};
use car_adv_control::report;
use car_adv_machine::vocabulary::{ArmingState, AutoResult, Measurement, OptionKey, Verdict};
use car_adv_policy::{
    arming::{Arming, Lent, Memo, States},
    measured::Table,
    registry::{self, Registry},
    seam::{Edges, Unavailable},
    statement::Catalogs,
};
use car_adv_store::state::{AdvancedState, Error, faults::Faults, seam::Tokens};
use car_config::Paths;
use car_machine::json::{Map, Value};
use car_policy::plug::Point;

pub const NOW: f64 = 1_800_000_000.0;
pub const THREAD: &str = "11111111-1111-4111-8111-111111111111";

#[derive(Debug)]
struct Fixed;
impl Tokens for Fixed {
    fn hex(&self, count: usize) -> String {
        "a".repeat(2 * count)
    }
}
impl car_config::Links for Fixed {
    fn is_symlink(&self, _: &std::path::Path) -> bool {
        false
    }
}

pub struct Room {
    pub store: AdvancedState,
    pub faults: Faults,
    pub home: PathBuf,
    catalogs: Catalogs,
    memo: Memo,
    before: RefCell<Option<(&'static str, &'static str)>>,
    trace: RefCell<Vec<String>>,
}

impl Room {
    pub fn new(name: &str) -> Self {
        let home = std::env::temp_dir().join(format!("car-direct-{name}-{}", std::process::id()));
        std::fs::create_dir(&home).unwrap();
        let path = home.to_str().unwrap();
        let paths = Paths::new(
            Some(path),
            path,
            &|_| None,
            car_config::Os::here(false, Arc::new(Fixed)),
        )
        .unwrap();
        Self {
            store: AdvancedState::new(
                paths,
                Arc::new(registry::shipped(false).unwrap()),
                Box::new(|| NOW),
                Arc::new(Fixed),
            ),
            faults: Faults::default(),
            catalogs: Catalogs::new(&home, Box::new(|| "en".into())),
            memo: Memo::default(),
            home,
            before: RefCell::default(),
            trace: RefCell::default(),
        }
    }

    pub fn writer(&self, sql: &str) {
        let db = rusqlite::Connection::open(&self.store.path).unwrap();
        db.busy_timeout(std::time::Duration::ZERO).unwrap();
        db.execute_batch(sql).unwrap();
    }
    pub fn intervene(&self, method: &'static str, sql: &'static str) {
        assert!(self.before.replace(Some((method, sql))).is_none());
    }
    pub fn trace(&self) -> Vec<String> {
        self.trace.take()
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        self.store.close();
        std::fs::remove_dir_all(&self.home).unwrap();
    }
}

impl Context for Room {
    fn state(&self) -> &AdvancedState {
        &self.store
    }
    fn faults(&self) -> &Faults {
        &self.faults
    }
    fn registry(&self) -> &Registry {
        &self.store.registry
    }
    fn paths(&self) -> &Paths {
        &self.store.paths
    }
    fn now(&self) -> f64 {
        NOW + 1.0
    }
    fn states(&self, _: bool, _: &[&str]) -> car_adv_store::state::Result<States> {
        Ok(States(vec![
            ("keep_going".into(), ArmingState::Armed),
            ("prompt_queue".into(), ArmingState::Armed),
        ]))
    }
    fn arming(&self) -> Arming<'_> {
        Arming::over(
            &self.store,
            &Fixed,
            self.registry(),
            &self.catalogs,
            Lent {
                view: Some(&|| Ok(Value::Null)),
                policy: &|| Err(Unavailable),
                measured: Some(&|| Ok(Table::default())),
                clock: &|| NOW,
                live: None,
            },
            &self.memo,
        )
    }
    fn faulted(&self, method: &str) -> Result<(), Error> {
        self.trace.borrow_mut().push(method.to_owned());
        if self.before.borrow().is_some_and(|(at, _)| at == method) {
            self.writer(self.before.take().unwrap().1);
        }
        if self.faults.raises(method) {
            Err(Error::state("unavailable"))
        } else {
            Ok(())
        }
    }
    fn wants(&self, _: Point) -> car_adv_store::state::Result<bool> {
        unreachable!()
    }
    fn owner(&self) -> Weak<dyn Owner> {
        unreachable!()
    }
    fn fleet(&self) -> &'static dyn fleet::Files {
        unreachable!()
    }
    fn power_tasks(&self) -> Box<dyn powertasks::Stand> {
        unreachable!()
    }
}

impl Live for Room {
    fn courier(&self) -> &dyn car_adv_courier::courier::main::Runtime {
        unreachable!()
    }
    fn current_windows(&self, _: &[(Window, Map)]) -> Option<Vec<Window>> {
        unreachable!()
    }
    fn stop_notices(&self, _: f64) -> Option<Vec<Value>> {
        unreachable!()
    }
    fn opens_codex(&self) -> Option<bool> {
        unreachable!()
    }
    fn update_offered(&self) -> Option<(String, bool)> {
        unreachable!()
    }
    fn account_notice(&self) -> Option<Value> {
        unreachable!()
    }
    fn autoswitch_notice(&self) -> Option<Value> {
        unreachable!()
    }
    fn agents_wait(&self, _: &Value, _: Option<&str>, _: bool) -> bool {
        unreachable!()
    }
    fn report(&self) -> Result<(Arc<report::flow::Flow>, Arc<dyn report::seam::Runtime>), ()> {
        unreachable!()
    }
    fn measure(&self, _: Made, _: Measurement, _: Option<&Value>, _: bool) -> Result<Map, ()> {
        unreachable!()
    }
    fn complete_measure(&self, _: Made, _: Measurement, _: Verdict, _: &str) -> Result<Map, ()> {
        unreachable!()
    }
}

impl Edges for Fixed {
    fn default_view(&self) -> Result<Value, Unavailable> {
        unreachable!()
    }
    fn default_live_view(&self) -> Result<Value, Unavailable> {
        unreachable!()
    }
    fn table_for(&self, _: Option<&str>) -> Result<Table, Unavailable> {
        unreachable!()
    }
    fn checked_for(
        &self,
        _: Option<&str>,
    ) -> Result<BTreeMap<Measurement, AutoResult>, Unavailable> {
        Ok(BTreeMap::new())
    }
    fn sending_points(&self) -> Vec<Point> {
        unreachable!()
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
