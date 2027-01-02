//! The scratch runtime and its implementations of the interfaces under test.
use super::*;

impl Looks for Fake {
    fn recent(&self, _since: f64) -> Result<Vec<Value>, Unreadable> {
        Ok(lock(&self.0).recent.iter().map(|each| text(each)).collect())
    }
    fn latest(&self, thread_id: &Value) -> Result<Option<Turn>, Unreadable> {
        Ok(lock(&self.0).turns.get(&thread_of(thread_id)).cloned())
    }
    fn between(&self, _: &Value, _: &Value, _: &Value) -> Result<i64, Unreadable> {
        Ok(0)
    }
    fn plan_statuses(&self, thread_id: &Value) -> Result<Option<Vec<String>>, Unreadable> {
        match lock(&self.0).plans.get(&thread_of(thread_id)) {
            None => Ok(None),
            Some(Ok(statuses)) => Ok(Some(statuses.clone())),
            Some(Err(())) => Err(Unreadable),
        }
    }
    fn goal(&self, _thread_id: &Value) -> Result<Option<String>, Unreadable> {
        Ok(None)
    }
    fn own(&self, _thread_id: &Value, _widened: bool) -> Result<bool, Unreadable> {
        Ok(true)
    }
    fn children(&self, parent: &Value) -> Result<Vec<Child>, Unreadable> {
        let mut home = lock(&self.0);
        home.lineage_reads += 1;
        match home.children.get(&thread_of(parent)) {
            None => Ok(Vec::new()),
            Some(Ok(children)) => Ok(children.clone()),
            Some(Err(())) => Err(Unreadable),
        }
    }
}

impl Edges for TestEdges {
    fn default_view(&self) -> Result<Value, Unavailable> {
        Err(Unavailable)
    }
    fn default_live_view(&self) -> Result<Value, Unavailable> {
        Err(Unavailable)
    }
    fn table_for(&self, _: Option<&str>) -> Result<Table, Unavailable> {
        Ok(Table::new())
    }
    fn checked_for(
        &self,
        _: Option<&str>,
    ) -> Result<BTreeMap<Measurement, AutoResult>, Unavailable> {
        Ok(Default::default())
    }
    fn sending_points(&self) -> Vec<Point> {
        vec![Point::Gates, Point::Text, Point::Sender, Point::Unloaded]
    }
    fn hook_follow(&self, _: bool) {}
    fn power_tasks_follow(&self, _: bool) {}
    fn account_forget(&self) {}
    fn usage_touched(&self, _: OptionKey) -> Vec<i64> {
        Vec::new()
    }
    fn usage_order_problem(
        &self,
        _: &BTreeMap<String, BTreeMap<OptionKey, i64>>,
        _: &[i64],
    ) -> (Option<String>, Option<String>) {
        (None, None)
    }
    fn usage_previews(&self, _: f64) -> Vec<(i64, Option<String>)> {
        Vec::new()
    }
    fn wording_problem(&self, _: &Value) -> Option<String> {
        None
    }
    fn wording_limit(&self) -> i64 {
        0
    }
    fn wording_placeholders(&self) -> Vec<String> {
        Vec::new()
    }
}

impl car_config::Links for NoLinks {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}

impl car_adv_store::state::seam::Tokens for Counter {
    fn hex(&self, count: usize) -> String {
        let mut held = lock(&self.0);
        *held += 1;
        let width = count * 2;
        let padded = format!("{:0>width$x}", *held);
        padded[padded.len() - width..].to_owned()
    }
}

impl View for TheView {
    fn now(&self) -> f64 {
        self.0
    }
    fn read_record(&self, _: &str) -> Read<Option<Record>> {
        Ok(None)
    }
    fn read_records(&self, _: &[RecordState]) -> Read<Vec<Record>> {
        Ok(Vec::new())
    }
    fn read_thread_enabled(&self, _: &str) -> Read<bool> {
        Ok(true)
    }
}

impl ProofFile for Handed {
    fn read(&self) -> Option<Value> {
        self.0.0.read()
    }
    fn present(&self) -> bool {
        self.0.0.present()
    }
    fn write(&self, value: &Value) -> bool {
        self.0.0.write(value)
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        self.shared.enter(|runtime| runtime.state.close());
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

impl Case {
    pub(super) fn new(capability: &str, made: Made, measured: Table) -> Case {
        Case::with_file(capability, made, measured, Arc::new(SharedFile::default()))
    }

    pub(super) fn with_file(
        capability: &str,
        made: Made,
        measured: Table,
        file: Arc<SharedFile>,
    ) -> Case {
        let base = scratch();
        let home = base.to_string_lossy().into_owned();
        let paths = car_config::Paths::new(
            Some(&home),
            &home,
            &|_| None,
            car_config::Os::here(false, Arc::new(NoLinks)),
        )
        .expect("paths");
        let definition = car_adv_policy::registry::definitions()
            .into_iter()
            .find(|definition| definition.id == capability)
            .expect("a shipped capability");
        let registry = Arc::new(Registry::new(vec![definition]).expect("registry"));
        let clock = Arc::new(Mutex::new(T0));
        let fake = Fake::default();
        let engine = Arc::new(Mutex::new(Some(ENGINE.to_owned())));
        let catalogs = Arc::new(Catalogs::new(locales(), Box::new(|| "en".to_owned())));
        let words: Words = Arc::new(
            move |key: &str, locale: Option<&str>, fields: &[(&str, String)]| {
                catalogs.text(key, locale, fields).ok().flatten()
            },
        );
        let world = LookWorld {
            looks: Arc::new(fake.clone()),
            words,
        };
        let proof = Arc::new(LocalProof::new(Box::new(Handed(Arc::clone(&file)))));
        let narrowing = {
            let (engine, measured) = (Arc::clone(&engine), measured.clone());
            Narrowing {
                proof,
                engine: Arc::new(move || lock(&engine).clone()),
                table: Arc::new(move |_| Some(measured.clone())),
            }
        };
        let view = object(&[
            ("status", text("ok")),
            (
                "engine",
                object(&[("found", Value::Bool(true)), ("version", text(ENGINE))]),
            ),
            (
                "capabilities",
                object(&[
                    (
                        "thread_eligibility",
                        object(&[("state", text("COMPATIBLE"))]),
                    ),
                    (
                        "outcome_observation",
                        object(&[("state", text("COMPATIBLE"))]),
                    ),
                    (
                        "not_loaded_recovery",
                        object(&[("state", text("COMPATIBLE"))]),
                    ),
                ]),
            ),
        ]);
        let ticking = Arc::clone(&clock);
        let options = Options {
            registry,
            clock: Arc::new(move || *lock(&ticking)),
            policy: Arc::new(|| Ok(car_adv_policy::policy::none())),
            view: Some(Arc::new(move || Ok(view.clone()))),
            measured: Some(Arc::new(move || Ok(measured.clone()))),
            live: None,
            catalogs: Catalogs::new(locales(), Box::new(|| "en".to_owned())),
            edges: Box::new(TestEdges),
            maker: Arc::new(
                move |definition: &CapabilityDef,
                      paths: &car_config::Paths|
                      -> Option<Box<dyn Code>> {
                    match (definition.id.as_str(), made) {
                        ("keep_going", Made::Plain) => keepgoing::make_with(paths, world.clone()),
                        ("keep_going", Made::Narrowed) => {
                            keepgoing::make_narrowed(paths, world.clone(), narrowing.clone())
                        }
                        ("subagent_parent", Made::Plain) => {
                            subagent::make_with(paths, world.clone())
                        }
                        ("subagent_parent", Made::Narrowed) => {
                            subagent::make_narrowed(paths, world.clone(), narrowing.clone())
                        }
                        _ => None,
                    }
                },
            ),
            tokens: Arc::new(Counter(Mutex::new(0))),
            log: None,
            auto_check: None,
        };
        let shared = Shared::new(paths, options);
        let case = Case {
            shared,
            clock,
            home: fake,
            file,
            engine,
            base,
        };
        case.arm(capability);
        case
    }

    /// Armed as a person arms it: confirming the warnings its statement shows.
    fn arm(&self, capability: &str) {
        self.shared.enter(|runtime| {
            let definition = runtime.registry.get(capability).expect("shipped").clone();
            let generation = runtime
                .state
                .meta()
                .ok()
                .and_then(|meta| meta.get("generation").cloned())
                .unwrap_or(Value::Null);
            let warnings = Value::Array(
                runtime
                    .arming()
                    .warnings(&definition, None)
                    .into_iter()
                    .map(|word| text(word.as_str()))
                    .collect(),
            );
            let answer = runtime
                .arming()
                .arm(&ArmRequest {
                    capability: text(capability),
                    state: text("armed"),
                    revision: Value::from(definition.revision),
                    generation,
                    acknowledged_version: text(ENGINE),
                    warnings,
                    also: Value::Null,
                    keep_on: Value::Bool(false),
                    actor: text("dashboard"),
                })
                .expect("the state read")
                .expect("armed");
            assert!(
                matches!(&answer, Value::Object(map) if map.get("done") == Some(&Value::Bool(true))),
                "{answer:?}"
            );
        });
    }

    fn now(&self) -> f64 {
        *lock(&self.clock)
    }

    pub(super) fn at(&self, seconds: f64) {
        *lock(&self.clock) = T0 + seconds;
    }

    /// P8: the tick and, where it answered an errand, the errand run (outside the runtime, as core runs it). Whether
    /// an errand was answered.
    pub(super) fn look(&self) -> bool {
        let view = TheView(self.now());
        let errands = self
            .shared
            .enter(|runtime| runtime.tick(&view))
            .expect("tick");
        let Some(errands) = errands else { return false };
        let mut guards = |body: &mut dyn FnMut(bool) -> Value| Ok(body(true));
        car_policy::plug::Errand::run(&errands, &view, &mut guards).expect("errand");
        true
    }

    /// P2: the words of every continuation of the capability's waiting.
    pub(super) fn waiting(&self) -> Vec<String> {
        let view = TheView(self.now());
        self.shared
            .enter(|runtime| runtime.records(&view))
            .expect("records")
            .iter()
            .map(|record| match record {
                Value::Object(map) => match map.get("words").or_else(|| map.get("prompt")) {
                    Some(Value::Str(words)) => words.as_str().unwrap_or_default().to_owned(),
                    _ => format!("{record:?}"),
                },
                _ => format!("{record:?}"),
            })
            .collect()
    }

    pub(super) fn keep(&self, thread: &str, count: i64, used: usize) {
        self.shared.enter(|runtime| {
            runtime
                .state
                .set_keep_going(&text(thread), &Value::from(count), &Value::Null)
                .expect("kept");
            for _ in 0..used {
                runtime
                    .state
                    .keep_going_used(&text(thread), &Value::Null)
                    .expect("used");
            }
        });
    }

    /// The local evidence as the store wrote it: (verified, contradicted, unknown, streak) of `route` on `engine`.
    pub(super) fn record(&self, route: Route, engine: &str) -> Option<(i64, i64, i64, i64)> {
        let written = self.file.0.read()?;
        let proofs = car_adv_policy::proof::Proofs::parse(&written)?;
        proofs.record(route, engine).map(|record| {
            (
                record.verified,
                record.contradicted,
                record.unknown,
                record.streak,
            )
        })
    }

    pub(super) fn written(&self) -> bool {
        self.file.0.present()
    }
}
