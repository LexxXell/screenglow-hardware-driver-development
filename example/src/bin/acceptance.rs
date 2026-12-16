//! Accepts a real light, with any driver of the project next door.
//!
//! ```text
//! acceptance find                                    what the drivers find, with everything needed below
//! acceptance alone DRIVER TRANSPORT VALUE [MINUTES]  without a person; 10 minutes by default
//! acceptance visit DRIVER TRANSPORT VALUE            with a person: about 3 minutes, answers are y, n or nothing
//! ```
//!
//! It uses `builtin_drivers`, so a driver that was registered there needs no change here. An agent whose person has no terminal
//! starts `visit` itself, passes each line on, translated if necessary, and writes the answers to standard input.

use std::io::{BufRead as _, Write as _};
use std::process::ExitCode;
use std::time::Duration;

use candela_driver::CandelaDriver;
use candela_driver::acceptance::{Effort, Pace, Person, alone, table, visit};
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
        ["alone", driver, transport, value, ref minutes @ ..] => {
            let minutes = minutes.first().and_then(|text| text.parse().ok()).unwrap_or(10);
            let effort = Effort { run: Duration::from_secs(60 * minutes), ..Effort::default() };
            alone(&scheduler.handle(), &device(driver, transport, value), effort)
        }
        ["visit", driver, transport, value] => {
            visit(&scheduler.handle(), &device(driver, transport, value), &mut Terminal, Pace::default())
        }
        _ => {
            eprintln!("usage: acceptance find | alone DRIVER TRANSPORT VALUE [MINUTES] | visit DRIVER TRANSPORT VALUE");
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
    let good = released.is_ok() && findings.iter().all(|finding| finding.good == Some(true));
    ExitCode::from(u8::from(!good))
}
