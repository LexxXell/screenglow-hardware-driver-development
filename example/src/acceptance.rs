//! The acceptance of a real light, for every ScreenGlow driver. It talks to the scheduler and knows no protocol.
//!
//! - [`alone`] needs nobody: connecting again and again, a long run at full rate, power.
//! - [`visit`] is for everything that only eyes and hands can settle. It shows something, asks one question that can be answered
//!   with yes or no, and notices by itself when the plug was pulled and put back. What the light reports is never asked.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use screenglow_core::color::Rgb8;
use screenglow_core::engine::backend::{DeviceOutput, LinkState, LinkStatus, OutputFrame};
use screenglow_core::model::DeviceId;
use screenglow_devices::{PowerProgress, SchedulerHandle};

/// Whoever sees the light. `None` means that there was no answer.
pub trait Person {
    fn tell(&mut self, text: &str);
    fn yes(&mut self, question: &str) -> Option<bool>;
}

/// One line of the result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub what: &'static str,
    /// `None` if nobody answered or the step was skipped.
    pub good: Option<bool>,
    /// The light itself, the driver, or the person.
    pub source: &'static str,
    pub detail: String,
}

/// How long the steps take.
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    /// One picture of a sequence.
    pub step: Duration,
    /// Waiting for the light, or for hands.
    pub patience: Duration,
    /// Without the plug.
    pub unplugged: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self { step: Duration::from_millis(900), patience: Duration::from_secs(90), unplugged: Duration::from_secs(10) }
    }
}

/// How thorough the part without a person is.
#[derive(Debug, Clone, Copy)]
pub struct Effort {
    /// Connections, one after another.
    pub rounds: u32,
    /// How long frames are sent without a pause.
    pub run: Duration,
    /// Frames per second that are offered.
    pub rate: u32,
    /// Waiting for a connection or a release.
    pub patience: Duration,
}

impl Default for Effort {
    fn default() -> Self {
        Self { rounds: 20, run: Duration::from_secs(600), rate: 30, patience: Duration::from_secs(90) }
    }
}

/// Independent expectations prepared before running the probe.
#[derive(Debug, Clone, Copy)]
pub struct Expectations {
    pub frame_points: usize,
    pub reported_points: Option<u16>,
    pub off: PowerExpectation,
    pub on: PowerExpectation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerExpectation {
    Reported,
    Observed,
    Unsupported,
}

impl PowerExpectation {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "reported" => Some(Self::Reported),
            "observed" => Some(Self::Observed),
            "unsupported" => Some(Self::Unsupported),
            _ => None,
        }
    }
}

struct Session<'a> {
    handle: &'a SchedulerHandle,
    device: &'a DeviceId,
    points: usize,
    expected: Expectations,
    rate: u32,
    patience: Duration,
    findings: Vec<Finding>,
}

impl<'a> Session<'a> {
    fn new(
        handle: &'a SchedulerHandle,
        device: &'a DeviceId,
        patience: Duration,
        expected: Expectations,
        rate: u32,
    ) -> Self {
        Self { handle, device, points: expected.frame_points, expected, rate, patience, findings: Vec::new() }
    }

    fn status(&self) -> LinkStatus {
        self.handle.statuses().get(self.device).cloned().unwrap_or_default()
    }

    fn show(&self, colors: &[Rgb8]) {
        let frame = OutputFrame { colors: Arc::from(colors), rate: self.rate };
        self.handle.publish(HashMap::from([(self.device.clone(), frame)]));
    }

    fn fill(&self, color: Rgb8) {
        self.show(&vec![color; self.points]);
    }

    fn connected(&self) -> bool {
        self.status().is_connected()
    }

    fn power(&self) -> Option<bool> {
        self.status().power
    }

    /// Connects with the independent expected layout and checks the reported capabilities.
    fn connect(&mut self) -> Option<Duration> {
        let start = Instant::now();
        self.fill([0, 0, 0]);
        let failed = |session: &Self| matches!(session.status().state, LinkState::Failed(_) | LinkState::Rejected(_));
        self.until(|session| session.connected() || failed(session))?;
        let status = self.status();
        (status.is_connected() && status.zones == self.expected.reported_points).then(|| start.elapsed())
    }

    /// Gives the light back. Returns how long it took until the driver reported it as free.
    fn release(&self) -> Option<Duration> {
        self.handle.publish(HashMap::new());
        self.until(|session| session.status().state == LinkState::Disconnected)
    }

    /// How long it took until `reached`, or `None` after the patience is over.
    fn until(&self, reached: impl FnMut(&Self) -> bool) -> Option<Duration> {
        self.within(self.patience, reached)
    }

    fn within(&self, limit: Duration, mut reached: impl FnMut(&Self) -> bool) -> Option<Duration> {
        let start = Instant::now();
        while start.elapsed() < limit {
            if reached(self) {
                return Some(start.elapsed());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    fn record(&mut self, what: &'static str, good: Option<bool>, source: &'static str, detail: impl Into<String>) {
        self.findings.push(Finding { what, good, source, detail: detail.into() });
    }

    /// Shows the pictures twice: once to notice them, once to look.
    fn sequence(&self, pictures: &[Vec<Rgb8>], step: Duration) {
        for _ in 0..2 {
            for picture in pictures {
                self.show(picture);
                std::thread::sleep(step);
            }
        }
    }
}

/// Everything that can be settled without a person. The light must not be used by anything else, and shows slow, dim colors.
pub fn alone(handle: &SchedulerHandle, device: &DeviceId, effort: Effort, expected: Expectations) -> Vec<Finding> {
    let mut session = Session::new(handle, device, effort.patience, expected, effort.rate);
    let (mut connecting, mut releasing) = (Duration::ZERO, Duration::ZERO);
    for round in 1..=effort.rounds {
        let Some(took) = session.connect() else {
            let detail = format!(
                "failed in round {round}: {:?}, expected points {:?}, reported {:?}",
                session.status().state,
                expected.reported_points,
                session.status().zones
            );
            session.record("connects", Some(false), "light", detail);
            return session.findings;
        };
        connecting = connecting.max(took);
        let Some(took) = session.release() else {
            let detail = format!("not free after round {round}: {:?}", session.status().state);
            session.record("released", Some(false), "driver", detail);
            return session.findings;
        };
        releasing = releasing.max(took);
    }
    let (rounds, points) = (effort.rounds, session.points);
    let detail = format!("{rounds} of {rounds}, at most {:.1} s, {points} points", connecting.as_secs_f32());
    session.record("connects", Some(true), "light", detail);
    let detail = format!("{rounds} of {rounds}, at most {:.1} s", releasing.as_secs_f32());
    session.record("released", Some(true), "driver", detail);

    if session.connect().is_none() {
        session.record("long run", Some(false), "light", "no connection");
        return session.findings;
    }
    let (good, detail) = long_run(&session, effort);
    session.record("long run", Some(good), "driver", detail);

    for (on, what, requirement) in [(false, "reports off", expected.off), (true, "reports on", expected.on)] {
        if requirement == PowerExpectation::Unsupported {
            session.record(what, None, "probe", "unsupported claim requires independent evidence");
            continue;
        }
        let since = Instant::now();
        session.handle.set_power(device, on);
        let limit = effort.patience.min(Duration::from_secs(10));
        let progress = |session: &Session<'_>| session.handle.power_progress(device, on, since);
        session.within(limit, |session| progress(session).is_some_and(|p| p != PowerProgress::Pending));
        let observed = progress(&session);
        let good = match requirement {
            PowerExpectation::Reported => Some(observed == Some(PowerProgress::Confirmed)),
            PowerExpectation::Observed if observed == Some(PowerProgress::Unconfirmed) => None,
            _ => Some(false),
        };
        session.record(
            what,
            good,
            "scheduler",
            format!("fresh request: {observed:?}; independent readback is still required"),
        );
    }
    let released = session.release().is_some();
    session.record("final release", Some(released), "scheduler", "independent release evidence belongs in the dossier");
    session.findings
}

/// Sends slowly changing colors, and compares the beginning with the end.
fn long_run(session: &Session, effort: Effort) -> (bool, String) {
    let start = Instant::now();
    let pause = Duration::from_secs(1) / effort.rate.max(1);
    let (mut lost, mut samples) = (0_u32, Vec::new());
    let mut connected = true;
    while start.elapsed() < effort.run {
        // A dim wave through all points. Nothing flashes.
        let wave = |point: usize| {
            let phase = start.elapsed().as_secs_f32() + point as f32 * 0.2;
            [0.0, 2.1, 4.2].map(|shift| (30.0 + 25.0 * (phase + shift).sin()) as u8)
        };
        session.show(&(0..session.points).map(wave).collect::<Vec<_>>());
        std::thread::sleep(pause);
        let status = session.status();
        lost += u32::from(connected && !status.is_connected());
        connected = status.is_connected();
        if connected && status.hz > 0.0 {
            samples.push((status.hz, status.wait_ms + status.write_ms));
        }
    }
    let quarter = samples.len() / 4;
    if quarter == 0 {
        return (false, "no frames were sent".to_owned());
    }
    let average = |part: &[(f64, f64)]| part.iter().map(|(_, delay)| delay).sum::<f64>() / part.len() as f64;
    let (first, last) = (average(&samples[..quarter]), average(&samples[samples.len() - quarter..]));
    let rate = samples.iter().map(|(hz, _)| hz).sum::<f64>() / samples.len() as f64;
    // Twice the delay and more than one picture later: a queue is growing somewhere.
    let grows = last > 2.0 * first && last - first > 50.0;
    let detail = format!(
        "{:.0} s, {rate:.0} frames per second, {lost} interruptions, delay {first:.0} ms at first and {last:.0} ms at the end",
        start.elapsed().as_secs_f32()
    );
    (lost == 0 && connected && !grows, detail)
}

/// The visit of a person. The light must not be used by anything else.
pub fn visit(
    handle: &SchedulerHandle,
    device: &DeviceId,
    person: &mut dyn Person,
    pace: Pace,
    expected: Expectations,
    rate: u32,
) -> Vec<Finding> {
    let mut visit = Session::new(handle, device, pace.patience, expected, rate);
    let Some(took) = visit.connect() else {
        let detail = format!("{:?}", visit.status().state);
        visit.record("connects", Some(false), "light", detail);
        return visit.findings;
    };
    let detail = format!("after {:.1} s, {} points", took.as_secs_f32(), visit.points);
    visit.record("connects", Some(true), "light", detail);
    person.tell("Please look at the light. This takes about three minutes, with up to five questions and one time pulling the plug.");

    let points = visit.points;
    let plain = [[255, 0, 0], [0, 255, 0], [0, 0, 255]].map(|color| vec![color; points]);
    visit.sequence(&plain, pace.step);
    visit.record("colors", person.yes("Was the whole light red, then green, then blue, in this order?"), "person", "");

    if points > 1 {
        let walk: Vec<Vec<Rgb8>> = (0..points)
            .map(|lit| (0..points).map(|point| if point == lit { [255, 255, 255] } else { [0, 0, 0] }).collect())
            .collect();
        // The whole way takes about as long for 5 points as for 250.
        let step = (pace.step * 5 / points as u32).max(Duration::from_millis(35));
        visit.sequence(&walk, step);
        visit.record(
            "order",
            person.yes("Did one white dot walk from one end to the other, without jumping?"),
            "person",
            "",
        );
    }

    visit.fill([12, 12, 12]);
    std::thread::sleep(pace.step);
    visit.record(
        "dark gray",
        person.yes("Is the light very dim now, evenly and without a color of its own?"),
        "person",
        "",
    );

    if expected.off != PowerExpectation::Unsupported && expected.on != PowerExpectation::Unsupported {
        visit.fill([255, 160, 60]);
        handle.set_power(device, false);
        let told = visit.until(|visit| visit.power() == Some(false) || !visit.connected()).is_some()
            && visit.power() == Some(false);
        if told {
            visit.record("off", Some(true), "light", "reported by the light");
        } else {
            visit.record(
                "off",
                person.yes("Is the light completely dark now?"),
                "person",
                "the light does not report it",
            );
        }
        handle.set_power(device, true);
        std::thread::sleep(pace.step);
        visit.record("on again", person.yes("Is it on again, in a warm orange?"), "person", "");
    }

    person.tell("Please pull the plug of the light now. I notice it myself.");
    if let Some(noticed) = visit.until(|visit| !visit.connected()) {
        std::thread::sleep(pace.unplugged);
        visit.fill([0, 255, 0]);
        person.tell("Noticed. Please put the plug back in.");
        let back = visit.until(Session::connected);
        let detail = back.map_or("it did not come back".to_owned(), |back| {
            format!(
                "noticed within {:.0} s, back after {:.0} s",
                noticed.as_secs_f32().ceil(),
                back.as_secs_f32().ceil()
            )
        });
        visit.record("plug", Some(back.is_some()), "light", detail);
    } else {
        visit.record("plug", None, "light", "not pulled, or not noticed");
    }
    visit.fill([0, 0, 0]);
    person.tell("That was all. Thank you!");
    visit.findings
}

/// The result as a table for the report.
pub fn table(findings: &[Finding]) -> String {
    let mut text = String::from("| What | Result | Confirmed by | Detail |\n| --- | --- | --- | --- |\n");
    for finding in findings {
        let result = match finding.good {
            Some(true) => "good",
            Some(false) => "**wrong**",
            None => "not answered",
        };
        let _ = writeln!(text, "| {} | {result} | {} | {} |", finding.what, finding.source, finding.detail);
    }
    text
}
