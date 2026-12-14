//! App API: uptime, delays, UTC clock, fault reporting and battery reading.

use super::*;

// --------
// API
// --------

#[inline(never)]
pub(super) extern "C" fn api_uptime_100us() -> u32 {
    crate::hal::uptime::now32()
}

#[inline(never)]
pub(super) extern "C" fn api_delay_ms(ms: u32) {
    crate::hal::delay::ms(syst_ref(), ms);
}

pub(super) extern "C" fn api_utc_get() -> u32 {
    app_ref().utc_secs()
}

pub(super) extern "C" fn api_utc_set(secs: u32) {
    app_ref().set_utc_secs(secs);
}

#[inline(never)]
pub(super) extern "C" fn api_app_fault(line: u32) -> ! {
    let _ = line;
    SCB::sys_reset();
}

#[inline(never)]
pub(super) extern "C" fn api_battery_raw12_avg() -> u16 {
    app_ref().battery_raw12_avg()
}
