//! Asks Bluetooth LE devices what they are, without writing to them.
//!
//! ```text
//! ble-survey-windows scan [SECONDS]      devices nearby, nearest first, as JSON
//! ble-survey-windows inspect ADDRESS     services, characteristics and everything that can be read, as JSON
//! ```
//!
//! `scan` asks for names but connects to nothing. `inspect` connects to one device, reads, and checks afterwards whether
//! Windows still reports a connection. It refuses a device that is connected already: another program uses it. No special
//! rights are needed. The output contains addresses; remove them before you share it. On Linux use `ble_survey.py`.

mod text;
#[cfg(windows)]
mod windows_ble;

#[cfg(not(windows))]
mod windows_ble {
    use std::time::Duration;

    use serde_json::Value;

    const ONLY: &str = "this program needs Windows; on Linux use ble_survey.py";

    pub fn scan(_: Duration) -> Result<Vec<Value>, String> {
        Err(ONLY.to_owned())
    }

    pub fn inspect(_: u64) -> Result<Value, String> {
        Err(ONLY.to_owned())
    }
}

use std::process::ExitCode;
use std::time::Duration;

use serde_json::Value;

fn run(arguments: &[String]) -> Result<Value, String> {
    let usage = "usage: ble-survey-windows scan [SECONDS] | inspect ADDRESS";
    match arguments {
        [command, rest @ ..] if command == "scan" && rest.len() < 2 => {
            let seconds = rest.first().map_or(Ok(8), |text| text.parse::<u64>());
            let seconds = seconds.map_err(|_| usage.to_owned())?.clamp(1, 120);
            windows_ble::scan(Duration::from_secs(seconds)).map(Value::Array)
        }
        [command, address] if command == "inspect" => {
            let address = text::parse_address(address).ok_or("an address looks like 02:00:00:00:00:0A")?;
            windows_ble::inspect(address)
        }
        _ => Err(usage.to_owned()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(result) => {
            println!("{result:#}");
            // A device that stays connected, or could only be read in part, needs attention.
            let trouble = result.get("problem").is_some() || result.get("released") == Some(&Value::Bool(false));
            ExitCode::from(u8::from(trouble))
        }
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}
