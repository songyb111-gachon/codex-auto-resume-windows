use super::*;
use car_machine::domain::record::RecordRef;
use car_policy::plug::{ClaimQuestion, GateQuestion};
use std::hint::black_box;
use std::sync::Barrier;
use std::time::Instant;

#[test]
#[ignore = "R8 baseline, run alone with --ignored --nocapture"]
fn nanoseconds_per_plug_call() {
    const CALLS: u128 = 10_000;
    let home = Home::new("latency");
    let plug = home.plain();
    let gates = GateQuestion::read_gates(&Value::Object(Default::default())).unwrap();
    let row = car_machine::json::from_str(r#"{"record_id":"own","phase":"claim"}"#).unwrap();
    let row = RecordRef::from_value(&row).unwrap();
    type Call<'a> = (&'static str, &'a (dyn Fn() + Sync + 'a));
    let calls: [Call<'_>; 3] = [
        ("wants", &|| {
            black_box(plug.wants(Point::Gates).unwrap());
        }),
        ("gate", &|| {
            let asked = GateQuestion::new("consent", row, &gates);
            black_box(plug.gate_question(asked).unwrap());
        }),
        ("claim_ledger", &|| {
            let mut absent = Absent;
            let asked = ClaimQuestion::new(&mut absent, row, NOW, &[Point::Records]);
            black_box(plug.claim_question(asked).unwrap());
        }),
    ];
    for (name, call) in calls {
        for _ in 0..100 {
            call();
        }
        for n in [1, 4] {
            let ready = Barrier::new(n + 1);
            let start = Barrier::new(n + 1);
            let elapsed = std::thread::scope(|scope| {
                let workers: Vec<_> = (0..n)
                    .map(|_| {
                        scope.spawn(|| {
                            ready.wait();
                            start.wait();
                            for _ in 0..CALLS {
                                call();
                            }
                        })
                    })
                    .collect();
                ready.wait();
                let before = Instant::now();
                start.wait();
                for worker in workers {
                    worker.join().unwrap();
                }
                before.elapsed()
            });
            println!(
                "{name} {n}: {} ns/call",
                elapsed.as_nanos() / (n as u128 * CALLS)
            );
        }
    }
}
