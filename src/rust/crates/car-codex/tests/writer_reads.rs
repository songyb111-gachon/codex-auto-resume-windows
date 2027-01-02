#[path = "support/desktop.rs"]
mod desktop;

use car_codex::{pairing, system::System};
use desktop::{Stand, main_path, row};

const ENGINE: &str = r"C:\tools\codex.exe";
const ONLY: &[(i64, i64)] = &[(20, 130)];
const BUSY: &[(i64, i64)] = &[(30, 90), (20, 130)];

#[test]
fn outside_writer_needs_the_same_two_clean_lock_reads() {
    let home = desktop::home();
    let file = home.join("writer.exe");
    std::fs::write(&file, []).unwrap();
    let path = file.to_str().unwrap();
    let mut stand = Stand::new(
        vec![
            row(10, 1, &main_path("26.1215.5372.0"), 100, true),
            row(20, 1, path, 130, false),
            row(30, 1, r"C:\tools\monitor.exe", 90, false),
        ],
        &[],
    );
    stand.signed_engines.push(path.to_string());
    stand.client_listener = Some((10, 20));
    let app = stand.process_identity(&10.into()).unwrap();
    for script in [[BUSY, ONLY, ONLY], [ONLY, BUSY, ONLY]] {
        stand
            .answers
            .lock()
            .unwrap()
            .extend(script.map(|a| a.to_vec()));
        let (found, _) =
            pairing::conversation_writer(&stand, &stand.rows, &app, "thread.lock").unwrap();
        assert_eq!(found.unwrap(), path.to_lowercase());
    }
    std::fs::remove_dir_all(home).unwrap();
}

fn look(answers: &[&[(i64, i64)]], cost: u64) -> (bool, Vec<f64>) {
    let app = main_path("26.1215.5372.0");
    let mut system = Stand::new(
        vec![
            row(10, 1, &app, 100, true),
            row(20, 10, ENGINE, 130, false),
            row(21, 10, ENGINE, 140, false),
            row(30, 1, r"C:\tools\monitor.exe", 90, false),
            row(31, 10, &app, 150, true),
            row(4242, 1, ENGINE, 160, false),
        ],
        &[],
    );
    system.unlisted = Some(30);
    system.cost_ms = cost;
    system
        .answers
        .lock()
        .unwrap()
        .extend(answers.iter().map(|a| a.to_vec()));
    let rows = system.processes_named(&[], &[]).unwrap();
    let main = system.process_identity(&10.into()).unwrap();
    let writer = pairing::conversation_writer(&system, &rows, &main, "thread.lock")
        .ok()
        .and_then(|a| a.0);
    let times = system.lock_times.into_inner().unwrap();
    eprintln!(
        "{answers:?} -> {writer:?}, {} lock questions at {times:?}",
        times.len()
    );
    (writer.as_deref() == Some(ENGINE), times)
}

#[test]
fn a_bystander_must_leave_and_two_clean_answers_must_agree() {
    let (ok, times) = look(&[ONLY], 4000);
    assert!(ok);
    assert_eq!(times.len(), 2);
    for script in [&[BUSY, ONLY, ONLY], &[ONLY, BUSY, ONLY]] {
        let (ok, times) = look(script, 4000);
        assert!(ok);
        assert_eq!(times.len(), 3);
        let mixed = usize::from(script[0] == ONLY);
        assert!(times[mixed + 1] - times[mixed] > 4.0);
    }
    let (ok, times) = look(&[BUSY], 0);
    assert!(!ok);
    assert_eq!(times.len(), 2);
    for script in [&[BUSY, ONLY, BUSY], &[ONLY, BUSY, BUSY]] {
        let (ok, times) = look(script, 0);
        assert!(!ok);
        assert_eq!(times.len(), 3);
    }
}

#[test]
fn never_retry_another_engine_an_app_helper_or_an_unreadable_process() {
    for other in [(21, 140), (31, 150), (4242, 160), (99, 110), (30, 91)] {
        let mixed = &[(20, 130), other][..];
        for script in [&[mixed, ONLY, ONLY], &[ONLY, mixed, ONLY]] {
            let (ok, times) = look(script, 0);
            assert!(!ok, "{other:?}");
            assert_eq!(times.len(), if script[0] == ONLY { 2 } else { 1 });
        }
    }
}

#[test]
fn no_change_of_writer_and_no_extension_of_a_slow_look() {
    let (ok, times) = look(&[BUSY, &[(21, 140)], ONLY], 0);
    assert!(!ok);
    assert_eq!(times.len(), 2);
    let (ok, times) = look(&[BUSY, ONLY, ONLY], 11000);
    assert!(!ok);
    assert!(times.len() < 3);
}

#[test]
fn two_equal_answers_count_only_when_the_second_came_in_time() {
    for (cost, right, asked) in [(14000, true, 2), (16000, false, 2), (31000, false, 1)] {
        let (ok, times) = look(&[ONLY], cost);
        assert_eq!(ok, right, "{cost} ms a question");
        assert_eq!(times.len(), asked, "{cost} ms a question");
    }
}

#[test]
fn a_late_answer_that_nobody_holds_the_lock_is_no_answer() {
    for (cost, known) in [(29000, true), (31000, false)] {
        let mut system = Stand::new(
            vec![
                row(10, 1, &main_path("26.1215.5372.0"), 100, true),
                row(20, 10, ENGINE, 130, false),
            ],
            &[],
        );
        system.cost_ms = cost;
        let app = system.process_identity(&10.into()).unwrap();
        let answer = pairing::conversation_writer(&system, &system.rows, &app, "thread.lock");
        assert_eq!(answer.is_ok(), known, "{cost} ms: {answer:?}");
        assert_eq!(system.lock_times.into_inner().unwrap().len(), 1);
    }
}
