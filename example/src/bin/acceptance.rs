//! Accepts a real light, with any driver of the project next door.
//!
//! ```text
//! acceptance find                                    what the drivers find, with everything needed below
//! acceptance (alone|visit) DRIVER TRANSPORT VALUE FRAME_POINTS REPORTED_POINTS_OR_0 RATE OFF ON
//! OFF and ON are reported, observed or unsupported. Use acceptance_gate.py for complete acceptance.
//! ```
//!
//! It uses `builtin_drivers`, so a driver that was registered there needs no change here. An agent whose person has no terminal
//! starts `visit` itself, passes each line on, translated if necessary, and writes the answers to standard input.

use std::io::{BufRead as _, Write as _};
use std::process::ExitCode;
use std::time::Duration;

use candela_driver::CandelaDriver;
use candela_driver::acceptance::{Effort, Expectations, Pace, Person, PowerExpectation, alone, table, visit};
use screenglow_core::model::{DeviceId, DriverId, Transport};
use screenglow_devices::{DriverOptions, Scheduler, builtin_drivers};

struct Terminal;

impl Person for Terminal {
    fn tell(&mut self, text: &str) {
        println!("{text}");
    }

    fn yes(&mut self, question: &str) -> Option<bool> {
        print!("{question} [y/n] ");
        std::io::stdout().flush().ok()?;
        let mut answer = String::new();
        std::io::stdin().lock().read_line(&mut answer).ok()?;
        match answer.trim().to_lowercase().chars().next() {
            Some('y') => Some(true),
            Some('n') => Some(false),
            _ => None,
        }
    }
}

fn find(scheduler: &Scheduler) {
    let handle = scheduler.handle();
    handle.search(Vec::new());
    std::thread::sleep(Duration::from_secs(12));
    let results = handle.scan_results();
    println!("{}", results.message);
    for found in results.devices {
        let DeviceId { driver, transport, value } = &found.device;
        println!(
            "{driver} {} {value}  {:?}, {:?} points, {:?} dBm",
            transport.as_str(),
            found.name,
            found.points,
            found.signal
        );
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let mut registry = builtin_drivers(&DriverOptions { bluetooth: true, ..DriverOptions::default() });
    // The example itself, unless it was installed into the project.
    if registry.drivers().all(|known| known.id.as_str() != "candela") {
        registry.register(CandelaDriver::default()).expect("a new identifier");
    }
    let scheduler = Scheduler::start(registry).expect("the threads of the drivers start");
    let device = |driver: &str, transport: &str, value: &str| {
        DeviceId::for_driver(DriverId::new(driver), Transport::from(transport.to_owned()), value)
    };
    let findings = match arguments[..] {
        ["find"] => {
            find(&scheduler);
            Vec::new()
        }
        [action @ ("alone" | "visit"), driver, transport, value, points, reported, rate, off, on] => {
            let parsed = || {
                let frame_points = points
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=usize::from(screenglow_core::model::MAX_LIGHT_POINTS)).contains(n))?;
                let count = reported.parse::<u16>().ok()?;
                if count != 0 && usize::from(count) != frame_points {
                    return None;
                }
                let rate = rate.parse::<u32>().ok().filter(|n| *n > 0)?;
                Some((
                    Expectations {
                        frame_points,
                        reported_points: (count != 0).then_some(count),
                        off: PowerExpectation::parse(off)?,
                        on: PowerExpectation::parse(on)?,
                    },
                    rate,
                ))
            };
            let Some((expected, rate)) = parsed() else {
                eprintln!("invalid independent expectations");
                return ExitCode::from(2);
            };
            let identity = device(driver, transport, value);
            if action == "alone" {
                alone(&scheduler.handle(), &identity, Effort { rate, ..Effort::default() }, expected)
            } else {
                visit(&scheduler.handle(), &identity, &mut Terminal, Pace::default(), expected, rate)
            }
        }
        _ => {
            eprintln!(
                "usage: acceptance find | (alone|visit) DRIVER TRANSPORT VALUE FRAME_POINTS REPORTED_POINTS_OR_0 RATE OFF ON"
            );
            return ExitCode::from(2);
        }
    };
    let released = scheduler.close();
    if !findings.is_empty() {
        println!("\n{}", table(&findings));
    }
    match &released {
        Ok(()) => println!("Every light is free again."),
        Err(problem) => println!("Not released: {problem}"),
    }
    println!(
        "Scheduler diagnostics only. Complete acceptance requires independent evidence and acceptance_gate.py verify."
    );
    let good = released.is_ok() && findings.iter().all(|finding| finding.good != Some(false));
    ExitCode::from(u8::from(!good))
}
