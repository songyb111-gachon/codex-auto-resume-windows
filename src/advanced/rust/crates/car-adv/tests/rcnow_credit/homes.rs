use super::super::*;

fn watch(h: &Home, name: &str) {
    let root = std::path::Path::new(&h.paths.home);
    let os = car_config::Os::here(false, Arc::new(Links));
    car_adv_codex::codex::inuse::tell(
        &h.paths.home,
        &root.join("no-codex.exe").to_string_lossy(),
        &root.join(name).to_string_lossy(),
        &os,
    )
    .unwrap();
}

fn opened(name: &str, first: &'static str, second: &'static str, approval: bool) -> Home {
    let h = home(name);
    h.verdict("mr", "pass");
    for owner in [first, second] {
        watch(&h, owner);
        h.rule(1, owner == second && approval);
        let shared = world(&[reply(50, RESET5, 2, false)]);
        look(&code(&h, &shared, None), &shared);
    }
    for rule in h.state.reset_rules(&Value::Null, &true.into()).unwrap() {
        assert_eq!(rule["base"], 0.into());
    }
    h
}

fn fill(h: &Home, owner: &'static str, at: f64, answer: &str) -> usize {
    watch(h, owner);
    h.at(at);
    let full = reply(100, RESET5, 2, false);
    let shared = world(&[full.clone(), full, answer.to_owned()]);
    let made = shared.world_of();
    let mut code = ResetCredit::new(
        h.paths.clone(),
        made.open.clone(),
        Arc::new(move || format!("00000000-0000-4000-8000-{:012}", at as u64)),
    );
    code.bind_to(h.bound());
    assert_eq!(look(&code, &shared), Value::Null);
    consumes(&shared)
}

#[test]
fn independent_fills() {
    for (a, b) in [("a", "b"), ("b", "a")] {
        let h = opened(&format!("fills-{a}"), a, b, false);
        assert_eq!(fill(&h, a, 901., RESET), 1);
        assert_eq!(
            fill(&h, b, 902., RESET),
            1,
            "the second home needs its own request"
        );
        assert_eq!(h.spends().len(), 2);
        assert_eq!(h.reasons(), ["spent", "spent"]);
        watch(&h, "third");
        h.at(903.);
        h.rule(0, false);
        assert_eq!(fill(&h, "third", 904., RESET), 0);
        assert!(h.reasons().contains(&"bound".to_owned()));
    }
}

#[test]
fn retained_spend() {
    let h = opened("retained", "a", "b", false);
    assert_eq!(fill(&h, "a", 901., RESET), 1);
    let db = rusqlite::Connection::open(&h.state.path).unwrap();
    db.execute("UPDATE credit_spends SET created_at=created_at-8*86400", [])
        .unwrap();
    assert_eq!(fill(&h, "b", 902., RESET), 1);
}

#[test]
fn lost_answer_waits_for_its_owner() {
    for (a, b) in [("a", "b"), ("b", "a")] {
        let h = opened(&format!("retry-{a}"), a, b, true);
        assert_eq!(
            fill(
                &h,
                a,
                901.,
                r#"{"raise":"adapter","code":"protocol_timeout"}"#
            ),
            1
        );
        let before = h.spends();
        assert_eq!(fill(&h, b, 1562., RESET), 0);
        assert_eq!(h.spends(), before);
        assert!(h.reasons().contains(&"ask_first".to_owned()));
        watch(&h, a);
        h.at(1563.);
        let shared = world(&[reply(100, RESET5, 2, false), RESET.to_owned()]);
        look(&code(&h, &shared, None), &shared);
        assert_eq!(consumes(&shared), 1);
        let spend = h.spends().pop().unwrap().into_object().unwrap();
        assert_eq!(spend["tries"], 2.into());
        assert_eq!(spend["outcome"], "reset".into());
    }
}
