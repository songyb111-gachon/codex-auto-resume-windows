use super::*;
use car_adv_codex::codex::inuse;

fn watch(c: &Card, name: &str) -> String {
    let path = c.home.join(name);
    std::fs::create_dir_all(&path).unwrap();
    inuse::tell(
        &c.paths().home,
        &c.home.join("no-codex.exe").to_string_lossy(),
        &path.to_string_lossy(),
        &car_config::Os::here(false, Arc::new(Fixed)),
    )
    .unwrap();
    resets::codex_home(c).unwrap()
}

fn first(c: &Card) -> Map {
    let view = resets::view(c).unwrap().into_object().unwrap();
    view["rules"]
        .clone()
        .into_array()
        .unwrap()
        .remove(0)
        .into_object()
        .unwrap()
}

#[test]
fn other_home_cannot_approve() {
    let c = Card::new();
    let a = watch(&c, "first");
    c.write(SEED);
    c.write("UPDATE reset_rules SET reason='ask_first'");
    c.db.bind_homes(resets::CREDIT, &a).unwrap();
    watch(&c, "second");
    let result = resets::credit_now(&c, &args(NOW)).unwrap();
    same(&result, UNKNOWN);
    let row = first(&c);
    assert_eq!(row["reason_key"], "homes.state.other_home".into());
    assert_eq!(
        c.db.reset_rules(&Value::Null, &true.into()).unwrap().len(),
        1
    );
    assert_eq!(
        resets::cancel(&c, &int(1), &int(0))
            .unwrap()
            .into_object()
            .unwrap()["done"],
        true.into()
    );
    inuse::forget(&c.paths().home);
}

#[test]
fn scheduled_and_immediate_credits_belong_to_the_creating_home() {
    let c = Card::new();
    let a = watch(&c, "first");
    c.check(resets::add(&c, &args(CREDIT)).unwrap(), ADDED, ADD_ORDER);
    c.write("UPDATE reset_rules SET state='ready', reason='ask_first'");
    assert_eq!(
        resets::credit_now(&c, &args(NOW))
            .unwrap()
            .into_object()
            .unwrap()["done"],
        true.into()
    );
    let b = watch(&c, "second");
    let rules = c.db.reset_rules(&Value::Null, &true.into()).unwrap();
    assert!(c.db.local_rules(&b, rules.clone()).unwrap().is_empty());
    assert_eq!(c.db.local_rules(&a, rules).unwrap().len(), 2);
    inuse::forget(&c.paths().home);
}

#[test]
fn pruning_keeps_only_the_parked_home_with_work() {
    use car_adv_store::state::journal;
    let c = Card::new();
    let a = watch(&c, "live");
    c.write(SEED);
    c.db.local_rules(&a, vec![]).unwrap();
    c.write(WINDOW);
    for i in 0..10 {
        let name = watch(&c, &format!("retired-{i}"));
        c.write(SEED);
        c.db.local_rules(&name, vec![]).unwrap();
        c.write(WINDOW);
        c.db.cancel_reset_rule(&int(i + 2), &int(201)).unwrap();
    }
    let parked = || {
        c.db.read(|db|Ok(db.unwrap().query_row(
        "SELECT count(*) FROM options WHERE choice GLOB 'reading:*' OR choice GLOB 'window:*'",[],|r|r.get::<_,i64>(0))?)).unwrap()
    };
    assert_eq!(parked(), 20);
    c.db.writing(|db| journal::prune(db, 200. + journal::EVENT_MAX_AGE + 10.))
        .unwrap();
    assert_eq!(parked(), 2);
    c.db.local_rules(&a, vec![]).unwrap();
    assert_eq!(c.db.windows().unwrap()[0].1["hits"], int(6));
    // Returning parked the final retired home. The next pass removes it too.
    c.db.writing(|db| journal::prune(db, 200. + journal::EVENT_MAX_AGE + 20.))
        .unwrap();
    assert_eq!(parked(), 0);
    inuse::forget(&c.paths().home);
}

#[test]
fn progress_follows_the_parked_window() {
    let c = Card::new();
    let a = watch(&c, "first");
    c.check(resets::add(&c, &args(CREDIT)).unwrap(), ADDED, ADD_ORDER);
    c.db.local_rules(&a, vec![]).unwrap();
    c.write(WINDOW);
    c.write("UPDATE reset_rules SET base=5, adopted_at=100");
    let b = watch(&c, "second");
    c.db.local_rules(&b, vec![]).unwrap();
    c.write("INSERT INTO windows VALUES ('codex',300,999,0,NULL,0,1,122,0)");
    let row = first(&c);
    assert_eq!(row["counted"], int(1));
    assert_eq!(row["next_reset"], int(800));
    c.write("DELETE FROM options WHERE choice GLOB 'window:*'");
    let unavailable = first(&c);
    assert_eq!(unavailable["counted"], Value::Null);
    assert_eq!(unavailable["next_reset"], Value::Null);
    inuse::forget(&c.paths().home);
}

#[test]
fn refusing_to_save_the_home_rolls_back_the_rule() {
    for request in [CREDIT, MESSAGE, NOW] {
        let c = Card::new();
        watch(&c, "first");
        c.write("CREATE TRIGGER no_home BEFORE INSERT ON options WHEN NEW.choice GLOB 'home:*' BEGIN SELECT RAISE(ABORT,'busy'); END");
        let result = if request == NOW {
            resets::credit_now(
                &c,
                &args(r#"{"generation":0,"bucket":"codex","minutes":300}"#),
            )
        } else {
            resets::add(&c, &args(request))
        };
        same(&result.unwrap(), UNAVAILABLE);
        assert!(
            c.db.reset_rules(&Value::Null, &Value::Null)
                .unwrap()
                .is_empty()
        );
        inuse::forget(&c.paths().home);
    }
}
