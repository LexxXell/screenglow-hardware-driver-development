//! The acceptance of the emulated bar. The person is played by a program that looks at the bar and at nothing else.

use std::time::{Duration, Instant};

use candela_driver::CandelaDriver;
use candela_driver::acceptance::{Effort, Expectations, Finding, Pace, Person, PowerExpectation, alone, table, visit};
use candela_driver::emulator::{Behavior, Emulator, Request};
use screenglow_core::model::{DeviceId, DriverId, Transport};
use screenglow_devices::{DriverRegistry, Scheduler};

type Color = [u8; 3];

struct Viewer<'a> {
    bar: &'a Emulator,
    /// What reaches the eye for each color: another light than intended, for a driver that mixes something up.
    eye: fn(Color) -> Color,
    since: Instant,
    questions: usize,
    answers: bool,
}

impl Viewer<'_> {
    /// The different pictures since the last question, in order.
    fn saw(&mut self) -> Vec<Vec<Color>> {
        let since = std::mem::replace(&mut self.since, Instant::now());
        let mut pictures: Vec<Vec<Color>> = Vec::new();
        for (when, colors) in self.bar.seen().shown {
            let colors: Vec<Color> = colors.into_iter().map(self.eye).collect();
            if when >= since && pictures.last() != Some(&colors) {
                pictures.push(colors);
            }
        }
        pictures
    }
}

impl Person for Viewer<'_> {
    fn tell(&mut self, text: &str) {
        if text.contains("pull the plug") {
            self.bar.change(|bar| bar.unplugged = true);
        } else if text.contains("back in") {
            self.bar.change(|bar| bar.unplugged = false);
        }
    }

    fn yes(&mut self, question: &str) -> Option<bool> {
        self.questions += 1;
        let saw = self.saw();
        let last = saw.last().cloned().unwrap_or_default();
        let all = |picture: &Vec<Color>, color: Color| picture.iter().all(|point| *point == color);
        let good = if question.contains("red, then green") {
            saw.windows(3)
                .any(|three| all(&three[0], [255, 0, 0]) && all(&three[1], [0, 255, 0]) && all(&three[2], [0, 0, 255]))
        } else if question.contains("white dot") {
            let dots: Vec<usize> =
                saw.iter().filter_map(|picture| picture.iter().position(|c| *c == [255; 3])).collect();
            dots.windows(last.len()).any(|way| way.iter().enumerate().all(|(at, dot)| at == *dot))
        } else if question.contains("very dim") {
            all(&last, [12, 12, 12])
        } else {
            self.bar.behavior().on
        };
        self.answers.then_some(good)
    }
}

/// Short, but long enough for every picture at 30 frames per second.
const QUICK: Pace =
    Pace { step: Duration::from_millis(150), patience: Duration::from_secs(10), unplugged: Duration::from_millis(300) };

fn set_up(behavior: Behavior) -> (Emulator, Scheduler, DeviceId) {
    let bar = Emulator::start("CN00BEEF", behavior).expect("a loopback port");
    let mut registry = DriverRegistry::new();
    registry.register(CandelaDriver::searching(vec![bar.address()])).expect("a valid identifier");
    let scheduler = Scheduler::start(registry).expect("a scheduler");
    let device = DeviceId::for_driver(DriverId::new("candela"), Transport::Other("udp".into()), "CN00BEEF");
    (bar, scheduler, device)
}

fn run(eye: fn(Color) -> Color, answers: bool) -> (Vec<Finding>, usize, Emulator) {
    let (bar, scheduler, device) = set_up(Behavior::default());
    let mut viewer = Viewer { bar: &bar, eye, since: Instant::now(), questions: 0, answers };
    let findings = visit(&scheduler.handle(), &device, &mut viewer, QUICK, EXPECTED, 30);
    let questions = viewer.questions;
    scheduler.close().expect("everything released");
    (findings, questions, bar)
}

#[test]
fn a_good_light_needs_four_questions_and_one_plug() {
    let (findings, questions, bar) = run(|color| color, true);
    assert!(findings.iter().all(|finding| finding.good == Some(true)), "{}", table(&findings));
    assert_eq!(questions, 4, "what the light reports itself is not asked");
    let from_light: Vec<&str> = findings.iter().filter(|finding| finding.source == "light").map(|f| f.what).collect();
    assert_eq!(from_light, ["connects", "off", "plug"]);
    assert_eq!(bar.seen().session, None);
}

#[test]
fn mixed_up_colors_are_found() {
    let (findings, ..) = run(|[red, green, blue]| [green, red, blue], true);
    let wrong: Vec<&str> = findings.iter().filter(|finding| finding.good == Some(false)).map(|f| f.what).collect();
    assert_eq!(wrong, ["colors"], "{}", table(&findings));
}

#[test]
fn no_answer_is_not_a_yes() {
    let (findings, ..) = run(|color| color, false);
    assert!(findings.iter().filter(|finding| finding.source == "person").all(|finding| finding.good.is_none()));
    assert!(table(&findings).contains("not answered"));
}

const EXPECTED: Expectations = Expectations {
    frame_points: 5,
    reported_points: Some(5),
    off: PowerExpectation::Reported,
    on: PowerExpectation::Reported,
};

const BRIEF: Effort = Effort { rounds: 3, run: Duration::from_secs(3), rate: 30, patience: Duration::from_secs(4) };

#[test]
fn a_good_light_passes_alone() {
    let (bar, scheduler, device) = set_up(Behavior::default());
    let findings = alone(&scheduler.handle(), &device, BRIEF, EXPECTED);
    assert!(findings.iter().all(|finding| finding.good == Some(true)), "{}", table(&findings));
    let names: Vec<&str> = findings.iter().map(|finding| finding.what).collect();
    assert_eq!(names, ["connects", "released", "long run", "reports off", "reports on", "final release"]);
    scheduler.close().expect("everything released");
    assert_eq!(bar.seen().session, None);
}

#[test]
fn a_light_that_does_not_become_free_fails_alone() {
    let unanswered = vec![Request::Close; 100];
    let (_bar, scheduler, device) = set_up(Behavior { unanswered, ..Behavior::default() });
    let findings = alone(&scheduler.handle(), &device, BRIEF, EXPECTED);
    let last = findings.last().expect("a finding");
    assert_eq!((last.what, last.good), ("released", Some(false)), "{}", table(&findings));
}

#[test]
fn a_light_that_drops_out_fails_the_long_run() {
    let (bar, scheduler, device) = set_up(Behavior::default());
    let handle = scheduler.handle();
    let findings = std::thread::scope(|scope| {
        let check = scope
            .spawn(|| alone(&handle, &device, Effort { rounds: 1, run: Duration::from_secs(8), ..BRIEF }, EXPECTED));
        std::thread::sleep(Duration::from_millis(1500));
        bar.change(|bar| bar.unplugged = true);
        std::thread::sleep(Duration::from_millis(3500));
        bar.change(|bar| bar.unplugged = false);
        check.join().expect("the check ends")
    });
    let run = findings.iter().find(|finding| finding.what == "long run").expect("a long run");
    assert_eq!(run.good, Some(false), "{}", table(&findings));
}

#[test]
fn an_impossible_identity_is_reported_at_once() {
    let (_bar, scheduler, device) = set_up(Behavior::default());
    let wrong = DeviceId { value: "not a serial number".into(), ..device };
    let start = Instant::now();
    let findings = alone(&scheduler.handle(), &wrong, Effort { patience: Duration::from_secs(60), ..BRIEF }, EXPECTED);
    assert!(findings[0].detail.contains("serial number on the bar"), "{}", table(&findings));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn the_probe_rejects_a_self_consistent_wrong_native_count() {
    let (_bar, scheduler, device) = set_up(Behavior { points: 20, ..Behavior::default() });
    let findings = alone(&scheduler.handle(), &device, BRIEF, EXPECTED);
    assert_eq!(findings[0].good, Some(false));
}
