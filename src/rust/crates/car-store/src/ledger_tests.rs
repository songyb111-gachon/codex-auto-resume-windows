#[cfg(test)]
mod properties {
    use super::super::*;
    use car_policy::plug::{Alternative, Hook, HookFailed, Plug};

    pub(super) struct NoLinks;
    impl Links for NoLinks {
        fn is_symlink(&self, _: &Path) -> bool {
            false
        }
    }

    #[derive(Clone, Copy)]
    enum Outcome {
        Defer,
        Hold,
        Invalid,
        Error,
        Panic,
    }

    impl Plug for Outcome {
        fn claim_ledger(
            &self,
            ledger: &mut dyn Ledger,
            _: &Value,
            _: f64,
            _: &[Point],
        ) -> Hook<Alternative> {
            ledger
                .execute("INSERT INTO other.t VALUES (2)", &[])
                .unwrap();
            assert!(
                ledger
                    .execute("INSERT INTO main.t VALUES (9)", &[])
                    .is_err()
            );
            match self {
                Self::Defer => Ok(Answer::Defer),
                Self::Hold => Ok(Answer::Is(Alternative::Hold)),
                Self::Invalid => Ok(Answer::Is(Alternative::Admit)),
                Self::Error => Err(HookFailed),
                Self::Panic => panic!("ledger broke after writing"),
            }
        }
    }

    #[test]
    fn savepoint_outcomes_leave_outer_transaction_and_remove_authorizer() {
        for outcome in [
            Outcome::Defer,
            Outcome::Hold,
            Outcome::Invalid,
            Outcome::Error,
            Outcome::Panic,
        ] {
            for carried in [&[][..], &[Point::Records][..]] {
                for row in [Value::Null, Value::Object(Default::default())] {
                    let connection = Connection::open_in_memory().unwrap();
                    connection.execute_batch("ATTACH ':memory:' AS other; CREATE TABLE other.t (x); CREATE TABLE main.t (x); BEGIN IMMEDIATE; INSERT INTO main.t VALUES (1)").unwrap();
                    let plug = Guarded::new(Box::new(outcome));
                    let held =
                        ledger_holds(&connection, &plug, &NoLinks, &row, 1.0, carried).unwrap();
                    let broke = matches!(outcome, Outcome::Error | Outcome::Panic);
                    assert_eq!(
                        held,
                        matches!(outcome, Outcome::Hold) || broke && !carried.is_empty()
                    );
                    assert!(!connection.is_autocommit());
                    let count: i64 = connection
                        .query_row("SELECT count(*) FROM other.t", [], |row| row.get(0))
                        .unwrap();
                    assert_eq!(
                        count,
                        i64::from(matches!(outcome, Outcome::Defer | Outcome::Invalid))
                    );
                    connection
                        .execute_batch("INSERT INTO main.t VALUES (3); COMMIT")
                        .unwrap();
                    assert!(connection.is_autocommit());
                    assert_eq!(
                        connection
                            .query_row("SELECT sum(x) FROM main.t", [], |row| row.get::<_, i64>(0))
                            .unwrap(),
                        4
                    );
                }
            }
        }
    }

    #[test]
    fn unwinding_the_scopes_uninstalls_authorizer_before_rolling_back_savepoint() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch("CREATE TABLE main.t (x); ATTACH ':memory:' AS other; CREATE TABLE other.t (x); BEGIN IMMEDIATE; INSERT INTO main.t VALUES (1)").unwrap();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _savepoint = Savepoint::begin(&connection).unwrap();
            let mut judge = Judge {
                attached: Vec::new(),
                links: &NoLinks,
            };
            let authorizer = Authorizer::install(&connection, &mut judge);
            authorizer
                .handle()
                .execute("INSERT INTO other.t VALUES (2)", &[])
                .unwrap();
            panic!("unwind the scopes");
        }));
        assert!(outcome.is_err());
        assert!(!connection.is_autocommit());
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM other.t", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
        connection
            .execute_batch("INSERT INTO main.t VALUES (3); COMMIT")
            .unwrap();
        assert!(connection.is_autocommit());
    }
}

#[cfg(test)]
mod checked {
    use super::super::*;
    use car_policy::plug::{ClaimDecision, ClaimQuestion, Hook, Plug};

    struct Checks;
    impl Plug for Checks {
        fn claim_question(&self, q: ClaimQuestion<'_>) -> Hook<ClaimDecision> {
            use car_machine::lax::FaultKind;
            let db = q.connection;
            assert_eq!(
                db.execute_fault("SELECT ?", &[Value::Null]).unwrap(),
                [vec![Value::Null]]
            );
            assert_eq!(
                db.execute_fault("ROLLBACK", &[]).unwrap_err().kind(),
                Some(FaultKind::Database)
            );
            assert_eq!(
                db.execute_fault("SELECT ?", &[]).unwrap_err().class(),
                "ProgrammingError"
            );
            assert_eq!(
                db.execute_fault("SELECT 1; SELECT 2", &[])
                    .unwrap_err()
                    .class(),
                "ProgrammingError"
            );
            assert_eq!(
                db.execute_fault("SELECT * FROM missing", &[])
                    .unwrap_err()
                    .kind(),
                Some(FaultKind::DatabaseOperation)
            );
            db.execute_fault("INSERT INTO other.t VALUES(5)", &[])
                .unwrap();
            Ok(Answer::Is(ClaimDecision::Hold))
        }
    }

    #[test]
    fn the_checked_provider_executes_inside_the_same_guard() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("ATTACH ':memory:' AS other; CREATE TABLE other.t(x); BEGIN IMMEDIATE")
            .unwrap();
        let plug = Guarded::new(Box::new(Checks));
        assert!(
            ledger_holds(
                &connection,
                &plug,
                &super::properties::NoLinks,
                &Value::Object(Default::default()),
                1.0,
                &[]
            )
            .unwrap()
        );
        assert_eq!(plug.failures(), 0);
        assert!(!connection.is_autocommit());
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM other.t", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        connection.execute_batch("COMMIT").unwrap();
    }
}
