//! A complete ScreenGlow hardware driver for the fictional Candela light bar.
//!
//! - [`protocol`]: packets, from `PROTOCOL.md`
//! - [`driver`]: the two traits of the driver API
//! - [`emulator`]: a bar played by this computer, with the faults of real ones
//! - [`acceptance`]: the acceptance of a real light, for any driver: first alone, then in one short visit of a person

pub mod acceptance;
pub mod driver;
pub mod emulator;
pub mod protocol;

pub use driver::CandelaDriver;
