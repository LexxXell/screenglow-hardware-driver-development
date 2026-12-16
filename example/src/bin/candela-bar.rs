//! A Candela bar in the terminal: shows what ScreenGlow sends, until it is ended with Ctrl+C.
//!
//! `candela-bar [SERIAL] [POINTS] [ADDRESS]`, by default CN00DEMO with 30 points on 0.0.0.0:7414.

use candela_driver::emulator::{Behavior, Emulator};
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let mut arguments = std::env::args().skip(1);
    let serial = arguments.next().unwrap_or_else(|| "CN00DEMO".into());
    let points = arguments.next().and_then(|points| points.parse().ok()).unwrap_or(30);
    let address = arguments.next().unwrap_or_else(|| "0.0.0.0:7414".into());
    let bar = Emulator::listen(&address, &serial, Behavior { points, ..Behavior::default() })?;
    println!("{serial} with {points} points listens on {}", bar.address());
    let mut last = String::new();
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let seen = bar.seen();
        let colors = bar.picture().unwrap_or_default();
        let edge = |color: Option<&[u8; 3]>| color.map_or("-".into(), |[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"));
        let line = format!(
            "session {} · {} · first {} last {}",
            if seen.session.is_some() { "open" } else { "none" },
            if bar.behavior().on { "on" } else { "off" },
            edge(colors.first()),
            edge(colors.last())
        );
        if line != last {
            println!("{line} · {} frames, {} wasted", seen.shown.len(), seen.wasted);
            last = line;
        }
    }
}
