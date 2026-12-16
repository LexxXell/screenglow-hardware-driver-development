//! The driver under the real scheduler of ScreenGlow, against an emulated bar and real datagrams.
//!
//! Each test names a promise that a driver makes. Copy this file for a new driver, replace the emulator, and keep
//! the promises.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use candela_driver::CandelaDriver;
use candela_driver::emulator::{Behavior, Emulator, Request};
use screenglow_core::color::Rgb8;
use screenglow_core::engine::backend::{DeviceOutput, LinkState, LinkStatus, OutputFrame};
use screenglow_core::model::{DeviceId, DriverId, Transport};
use screenglow_devices::{DeviceDriver, DeviceError, DriverRegistry, Scheduler, SchedulerHandle};

const SERIAL: &str = "CN00BEEF";

fn device(value: &str) -> DeviceId {
    DeviceId::for_driver(DriverId::new("candela"), Transport::Other("udp".into()), value)
}

/// One bar, and a scheduler that knows only this driver.
fn start(behavior: Behavior) -> (Emulator, Scheduler, SchedulerHandle) {
    let bar = Emulator::start(SERIAL, behavior).expect("a loopback port");
    let mut registry = DriverRegistry::new();
    registry.register(CandelaDriver::searching(vec![bar.address()])).expect("a valid identifier");
    let scheduler = Scheduler::start(registry).expect("a scheduler");
    let handle = scheduler.handle();
    (bar, scheduler, handle)
}

fn ramp(points: u8, seed: u8) -> Vec<Rgb8> {
    (0..points).map(|point| [seed, point, 200 - point]).collect()
}

fn show(handle: &SchedulerHandle, device: &DeviceId, colors: &[Rgb8]) {
    handle.publish(HashMap::from([(device.clone(), OutputFrame { colors: Arc::from(colors), rate: 60 })]));
}

fn status(handle: &SchedulerHandle, device: &DeviceId) -> LinkStatus {
    handle.statuses().get(device).cloned().unwrap_or_default()
}

fn wait(what: &str, mut reached: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !reached() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

// ----- identity ------------------------------------------------------------------------

#[test]
fn every_spelling_of_a_serial_number_names_one_bar() {
    let driver = CandelaDriver::default();
    let endpoint = driver.endpoint(&device(SERIAL)).expect("valid");
    for spelling in ["cn00beef", "Cn00BeEf", " CN00BEEF "] {
        assert_eq!(driver.endpoint(&device(spelling)), Ok(endpoint.clone()), "{spelling:?}");
    }
    assert_ne!(driver.endpoint(&device("CN00BEE0")), Ok(endpoint));
    let other_transport = DeviceId::for_driver(DriverId::new("candela"), Transport::Ble, SERIAL);
    for wrong in [device(""), device("CN00BEE"), device("192.0.2.7:7414"), other_transport] {
        assert!(matches!(driver.endpoint(&wrong), Err(DeviceError::Configuration(_))), "{wrong}");
    }
}

#[test]
fn a_search_finds_bars_with_their_identity_and_points() {
    let (_bar, scheduler, handle) = start(Behavior { points: 42, ..Behavior::default() });
    handle.search(Vec::new());
    wait("the search", || handle.scan_results().message.contains("found"));
    let found = handle.scan_results().devices;
    assert_eq!(found.len(), 1, "once, although it answers every question: {found:?}");
    assert_eq!((found[0].device.clone(), found[0].points), (device(SERIAL), Some(42)));
    scheduler.close().expect("everything released");
}

// ----- frames --------------------------------------------------------------------------

#[test]
fn a_frame_arrives_with_every_native_point_in_order() {
    let (bar, scheduler, handle) = start(Behavior { points: 200, on: false, ..Behavior::default() });
    let device = device(SERIAL);
    show(&handle, &device, &ramp(200, 9));
    wait("the picture", || bar.picture() == Some(ramp(200, 9)));
    let status = status(&handle, &device);
    assert!(status.is_connected());
    assert_eq!((status.zones, status.power), (Some(200), Some(false)), "reported by the bar");
    assert!(bar.seen().power_commands.is_empty(), "connecting switches nothing on");
    scheduler.close().expect("everything released");
    assert_eq!((bar.seen().session, bar.picture()), (None, Some(ramp(200, 9))), "free, and the picture stays");
}

#[test]
fn the_bar_gets_no_more_frames_than_it_accepts() {
    let (bar, scheduler, handle) = start(Behavior { rate: 10, ..Behavior::default() });
    let device = device(SERIAL);
    let started = Instant::now();
    let mut seed = 0;
    while started.elapsed() < Duration::from_secs(2) {
        seed = (seed + 1) % 250;
        show(&handle, &device, &ramp(5, seed));
        std::thread::sleep(Duration::from_millis(10));
    }
    let (shown, took) = (bar.seen().shown.len(), started.elapsed().as_secs_f64());
    assert!((5..=3 + (10.0 * took) as usize).contains(&shown), "10 per second for {took:.1} s, got {shown}");
    assert_eq!(bar.seen().wasted, 0);
    scheduler.close().expect("everything released");
}

#[test]
fn a_slow_bar_shows_the_newest_frame_instead_of_a_queue() {
    let (bar, scheduler, handle) = start(Behavior { frame_time: Duration::from_millis(120), ..Behavior::default() });
    let device = device(SERIAL);
    show(&handle, &device, &ramp(5, 0));
    wait("the first picture", || bar.picture().is_some());
    for seed in 1..=60 {
        show(&handle, &device, &ramp(5, seed));
        std::thread::sleep(Duration::from_millis(10));
    }
    let published = Instant::now();
    wait("the newest picture", || bar.picture() == Some(ramp(5, 60)));
    // At most the two frames in the buffers of the bar are older, so it cannot lag behind.
    assert!(published.elapsed() < Duration::from_millis(900), "{:?}", published.elapsed());
    assert!(bar.seen().shown.len() < 30, "obsolete frames were skipped: {}", bar.seen().shown.len());
    assert_eq!(bar.seen().wasted, 0, "no frame was sent without a free buffer");
    scheduler.close().expect("everything released");
}

#[test]
fn an_unchanged_picture_is_refreshed_before_the_bar_starts_its_own_program() {
    let (bar, scheduler, handle) = start(Behavior::default());
    let device = device(SERIAL);
    show(&handle, &device, &ramp(5, 7));
    wait("four pictures", || bar.seen().shown.len() >= 4);
    let shown = bar.seen().shown;
    assert!(shown.iter().all(|(_, colors)| *colors == ramp(5, 7)));
    for pair in shown.windows(2) {
        assert!(pair[1].0 - pair[0].0 < Duration::from_secs(2), "the bar would have taken over");
    }
    scheduler.close().expect("everything released");
}

#[test]
fn a_changed_number_of_points_changes_the_frames() {
    let (bar, scheduler, handle) = start(Behavior::default());
    let device = device(SERIAL);
    show(&handle, &device, &ramp(5, 1));
    wait("the first picture", || bar.picture() == Some(ramp(5, 1)));
    bar.change(|bar| bar.points = 8);
    wait("the report", || status(&handle, &device).zones == Some(8));
    // The engine may still be on its way to the new length.
    show(&handle, &device, &ramp(5, 2));
    std::thread::sleep(Duration::from_millis(100));
    show(&handle, &device, &ramp(8, 3));
    wait("the longer picture", || bar.picture() == Some(ramp(8, 3)));
    assert_eq!(bar.seen().opened, 1, "a wrong length is refused, it does not cost the connection");
    scheduler.close().expect("everything released");
}

// ----- power ---------------------------------------------------------------------------

#[test]
fn power_is_confirmed_only_by_the_bar() {
    let (bar, scheduler, handle) = start(Behavior::default());
    let device = device(SERIAL);
    show(&handle, &device, &ramp(5, 1));
    wait("the connection", || status(&handle, &device).is_connected());
    handle.set_power(&device, false);
    wait("off", || status(&handle, &device).power == Some(false));
    assert_eq!((bar.behavior().on, bar.seen().power_commands), (false, vec![false]));
    let shown = bar.seen().shown.len();
    for seed in 10..20 {
        show(&handle, &device, &ramp(5, seed));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(bar.seen().shown.len(), shown, "no frames for a light that is off");
    handle.set_power(&device, true);
    wait("the picture returns", || bar.picture() == Some(ramp(5, 19)));
    scheduler.close().expect("everything released");
}

#[test]
fn a_lost_answer_is_settled_by_what_the_bar_reports() {
    let (bar, scheduler, handle) = start(Behavior::default());
    let device = device(SERIAL);
    show(&handle, &device, &ramp(5, 1));
    wait("the connection", || status(&handle, &device).is_connected());
    bar.change(|bar| bar.unanswered = vec![Request::Power]);
    let asked = Instant::now();
    handle.set_power(&device, false);
    wait("the truth", || {
        handle
            .power_progress(&device, false, asked)
            .is_some_and(|progress| format!("{progress:?}").contains("Confirmed"))
    });
    assert!(!bar.behavior().on);
    assert!(bar.seen().power_commands.iter().all(|on| !on), "repeated, but never contradicted");
    assert!(bar.seen().opened >= 2, "a new session read the state");
    scheduler.close().expect("everything released");
}

// ----- connections ---------------------------------------------------------------------

#[test]
fn a_bar_that_lost_power_gets_the_newest_frame_when_it_returns() {
    let (bar, scheduler, handle) = start(Behavior::default());
    let device = device(SERIAL);
    show(&handle, &device, &ramp(5, 1));
    wait("the picture", || bar.picture() == Some(ramp(5, 1)));
    bar.change(|bar| bar.unplugged = true);
    wait("the loss", || !status(&handle, &device).is_connected());
    show(&handle, &device, &ramp(5, 2));
    show(&handle, &device, &ramp(5, 3));
    wait("waiting for it", || status(&handle, &device).state == LinkState::Waiting);
    let before = bar.seen().shown.len();
    bar.change(|bar| bar.unplugged = false);
    wait("the newest picture", || bar.seen().shown.len() > before);
    assert_eq!(bar.seen().shown[before].1, ramp(5, 3), "nothing older comes first");
    scheduler.close().expect("everything released");
}

#[test]
fn a_bar_used_by_another_program_is_waited_for() {
    let (bar, scheduler, handle) = start(Behavior { busy: true, ..Behavior::default() });
    let device = device(SERIAL);
    show(&handle, &device, &ramp(5, 1));
    wait("the reason", || status(&handle, &device).state == LinkState::Waiting);
    assert_eq!(bar.seen().opened, 0);
    bar.change(|bar| bar.busy = false);
    wait("the picture", || bar.picture() == Some(ramp(5, 1)));
    scheduler.close().expect("everything released");
}

#[test]
fn an_attempt_cancelled_before_its_answer_leaves_no_session() {
    // OPEN needs longer than the driver waits for it: it arrives when nobody wants it any more.
    let (bar, scheduler, handle) = start(Behavior { open_delay: Duration::from_millis(400), ..Behavior::default() });
    let device = device(SERIAL);
    show(&handle, &device, &ramp(5, 1));
    wait("the attempt", || status(&handle, &device).state == LinkState::Connecting);
    std::thread::sleep(Duration::from_millis(50));
    handle.publish(HashMap::new());
    // Longer than the OPEN was on its way, shorter than the lease: only the driver can have prevented it.
    std::thread::sleep(Duration::from_millis(1500));
    let seen = bar.seen();
    assert_eq!((seen.session, seen.expired), (None, 0), "ended by CLOSE, not by the lease");
    scheduler.close().expect("everything released");
}

#[test]
fn a_dropped_connection_falls_silent() {
    // Without the scheduler, as after a panic: the connection is dropped, not closed.
    let bar = Emulator::start(SERIAL, Behavior::default()).expect("a loopback port");
    bar.change(|bar| bar.lost = vec![Request::Close]);
    let driver = CandelaDriver::searching(vec![bar.address()]);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
    runtime.block_on(async {
        drop(driver.connect(&device(SERIAL), &|| {}).await.expect("a session"));
        assert!(driver.release(&device(SERIAL)).await.is_err(), "the bar confirmed nothing");
        tokio::time::sleep(Duration::from_millis(4500)).await;
        assert_eq!((bar.seen().session, bar.seen().expired), (None, 1), "a task that still talks would keep it open");
        assert_eq!(driver.release(&device(SERIAL)).await, Ok(()), "now it must have ended");
    });
}

#[test]
fn a_bar_that_does_not_confirm_its_release_stays_reserved() {
    let (bar, scheduler, handle) = start(Behavior::default());
    let (device, other_spelling) = (device(SERIAL), device("cn00beef"));
    show(&handle, &device, &ramp(5, 1));
    wait("the picture", || bar.picture() == Some(ramp(5, 1)));
    // It hears neither CLOSE nor anything else, but keeps its session until the lease is over.
    bar.change(|bar| bar.lost = vec![Request::Close]);
    let removed = Instant::now();
    show(&handle, &other_spelling, &ramp(5, 2));
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(bar.seen().opened, 1, "nobody else connects while the bar may still be ours");
    assert!(!status(&handle, &other_spelling).is_connected());
    wait("the new owner", || bar.picture() == Some(ramp(5, 2)));
    assert!(removed.elapsed() > Duration::from_secs(3), "only the end of the lease was a confirmation");
    assert_eq!((bar.seen().opened, bar.seen().expired), (2, 1));
    bar.change(|bar| bar.lost.clear());
    scheduler.close().expect("everything released");
}

#[test]
fn stopping_names_a_bar_that_could_not_be_released() {
    let (bar, scheduler, handle) = start(Behavior::default());
    let device = device(SERIAL);
    show(&handle, &device, &ramp(5, 1));
    wait("the picture", || bar.picture() == Some(ramp(5, 1)));
    bar.change(|bar| bar.lost = vec![Request::Close]);
    let problem = scheduler.close().expect_err("the bar confirmed nothing");
    assert_eq!(problem.devices.len(), 1);
    assert_eq!(problem.devices[0].0, device);
    assert!(problem.drivers.is_empty(), "the driver itself ended: {problem}");
}
