//! Low-level MCU helpers (AT32F421): clock, delays, ADC, UART, uptime timer, debouncing, wear leveling.

pub mod adc;
pub mod clock;
pub mod debounce;
pub mod delay;
pub mod uptime;
pub mod uart;
pub mod wear_leveled;
