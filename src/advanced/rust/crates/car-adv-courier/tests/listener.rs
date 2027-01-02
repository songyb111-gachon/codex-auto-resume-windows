//! The process counts belong to this test alone.
use car_adv_courier::courier;
use car_machine::json::Value;
use courier::api::{Service, start};
use courier::remote::{Failed, Layer};
use courier::resident::Served;
use std::sync::Arc;

#[path = "listener/service.rs"]
mod fixture;
use fixture::service;

#[test]
fn two_hundred_starts_and_double_stops_release_the_port_threads_and_handles() {
    let mut server = start(service(), 0).unwrap();
    server.close();
    // Measure after the first bind and close so Winsock and the test harness are warm.
    let counts = || {
        (
            car_platform::win::handle_count().unwrap(),
            car_platform::ownnumbers::threads().unwrap(),
        )
    };
    let initial = counts();
    for _ in 0..200 {
        let mut next = start(service(), server.port).unwrap();
        next.close();
        next.close();
    }
    let final_counts = counts();
    eprintln!("200 starts and stops, handles and threads {initial:?} -> {final_counts:?}");
    assert_eq!(initial, final_counts);
}
