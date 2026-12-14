//! App API: frequency, PTT, power, modulation, tones, squelch, gain and scanning.

use super::*;

#[inline(never)]
pub(super) extern "C" fn api_set_rx_freq(hz: u32) {
    app_ref().radio_mut().set_frequency(hz);
}

#[inline(never)]
pub(super) extern "C" fn api_set_tx_freq(hz: u32) {
    app_ref().radio_mut().set_tx_frequency(hz);
}

#[inline(never)]
pub(super) extern "C" fn api_set_ptt(on: bool) {
    let (app, syst) = (app_ref(), syst_ref());
    app.set_ptt(syst, on);
}

#[inline(never)]
pub(super) extern "C" fn api_read_rssi() -> u16 {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().rssi(syst)
}

#[inline(never)]
pub(super) extern "C" fn api_set_modulation(mode: u8) {
    app_ref()
        .radio_mut()
        .set_modulation(modulation_from_raw(mode));
}

#[inline(never)]
pub(super) extern "C" fn api_set_power(level: u8) {
    app_ref().radio_mut().set_power(power_from_raw(level));
}

#[inline(never)]
pub(super) extern "C" fn api_set_subaudio_tx(code: u16) {
    app_ref()
        .radio_mut()
        .set_subaudio_tx(subaudio_from_code(code));
}

#[inline(never)]
pub(super) extern "C" fn api_set_subaudio_rx(code: u16) {
    app_ref()
        .radio_mut()
        .set_subaudio_rx(subaudio_from_code(code));
}

#[inline(never)]
pub(super) extern "C" fn api_tone_on(hz_div10: u16) {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().rtone_on(syst, hz_div10);
}

#[inline(never)]
pub(super) extern "C" fn api_tone_off() {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().rtone_off(syst);
}

#[inline(never)]
pub(super) extern "C" fn api_set_speaker(on: bool) {
    app_ref().radio_mut().set_speaker(on);
}

#[inline(never)]
pub(super) extern "C" fn api_read_mic_level() -> u8 {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().read_mic_level(syst)
}

#[inline(never)]
pub(super) extern "C" fn api_get_master_freq() -> u32 {
    app_ref().master_freq_hz()
}

#[inline(never)]
pub(super) extern "C" fn api_subaudio_index_of_code(code: u16) -> i32 {
    subaudio_index(subaudio_from_code(code))
}

#[inline(never)]
pub(super) extern "C" fn api_subaudio_code_of_index(v: i32) -> u16 {
    subaudio_to_code(subaudio_from_index(v))
}

#[inline(never)]
pub(super) extern "C" fn api_subaudio_format(v: i32, out: *mut u8, cap: u16) -> u16 {
    use core::fmt::Write;
    if out.is_null() || cap == 0 {
        return 0;
    }
    let sub = subaudio_from_index(v);
    let mut buf: crate::ui::TextBuf<16> = crate::ui::TextBuf::new();
    match sub {
        crate::device::radio::SubAudio::None => {
            let _ = buf.write_str("OFF");
        }
        crate::device::radio::SubAudio::Ctcss(hz) => {
            crate::ui::num(&mut buf, hz as u32 / 10, 1);
            let _ = buf.write_str(".");
            crate::ui::num(&mut buf, hz as u32 % 10, 1);
            let _ = buf.write_str("Hz");
        }
        crate::device::radio::SubAudio::Dcs { code, inverted } => {
            let _ = buf.write_str("D");
            for shift in [6, 3, 0] {
                let _ = buf.write_char((b'0' + (code >> shift & 7) as u8) as char);
            }
            let _ = buf.write_str(if inverted { "I" } else { "N" });
        }
    }
    let s = buf.as_str().as_bytes();
    let n = s.len().min(cap as usize);
    unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), out, n) };
    n as u16
}

#[inline(never)]
pub(super) extern "C" fn api_set_bandwidth(wide: bool) {
    app_ref().radio_mut().set_wide_bandwidth(wide);
}

#[inline(never)]
pub(super) extern "C" fn api_set_sql_level(level: u8) {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().set_sql_level(syst, level);
}

#[inline(never)]
pub(super) extern "C" fn api_set_monitor(on: bool) {
    app_ref().radio_mut().set_monitor(on);
}

#[inline(never)]
pub(super) extern "C" fn api_enter_rx() {
    let (app, syst) = (app_ref(), syst_ref());
    unsafe { APP_HOLDS_RX = true };
    app.radio_mut().enter_rx(syst);
}

#[inline(never)]
pub(super) extern "C" fn api_retune_rx(hz: u32, wide: bool) {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().retune_rx(syst, hz, wide);
}

#[inline(never)]
pub(super) extern "C" fn api_read_rf_gains(out: *mut u16) -> bool {
    if out.is_null() {
        return false;
    }
    let (app, syst) = (app_ref(), syst_ref());
    let (lnas, lna, pga, if_gain) = app.radio_mut().read_rf_gains(syst);
    unsafe {
        out.write(lnas as u16);
        out.add(1).write(lna as u16);
        out.add(2).write(pga as u16);
        out.add(3).write(if_gain);
    }
    true
}

#[inline(never)]
pub(super) extern "C" fn api_adjust_rf_gain(menu: u8, up: bool) {
    if menu > 3 {
        return;
    }
    let (app, syst) = (app_ref(), syst_ref());
    // ABI is 0-based to match the order `read_rf_gains` writes them out; the
    // driver numbers the same four stages from 1.
    app.radio_mut().adjust_rf_gain(syst, menu + 1, up);
}

#[inline(never)]
pub(super) extern "C" fn api_set_tx_enabled(on: bool) {
    unsafe { APP_TX_ENABLED = on };
}

#[inline(never)]
pub(super) extern "C" fn api_tx_state() -> u32 {
    let app = app_ref();
    (app.is_transmitting() as u32) | ((app.tx_prohibited() as u32) << 1)
}

#[inline(never)]
pub(super) extern "C" fn api_get_master_wide() -> bool {
    let app = app_ref();
    app.side_wide_band(app.master_index())
}

#[inline(never)]
pub(super) extern "C" fn api_squelch_open() -> bool {
    if unsafe { APP_HOLDS_RX } {
        app_ref().rssi_open()
    } else {
        let (app, syst) = (app_ref(), syst_ref());
        app.radio_mut().chip_squelch_open(syst)
    }
}

#[inline(never)]
pub(super) extern "C" fn api_set_subaudio_scan_filter(on: bool) {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().set_subaudio_scan_filter(syst, on);
}

#[inline(never)]
pub(super) extern "C" fn api_detect_subaudio() -> i32 {
    let (app, syst) = (app_ref(), syst_ref());
    match app.radio_mut().detect_subaudio_raw(syst) {
        RawTone::None => -1,
        RawTone::Ctcss(raw) => {
            let tenths = radio::ctcss_raw_to_tenths_hz(raw);
            match radio::find_standard_ctcss(tenths, &settings::CTCSS_TABLE) {
                Some(hz) => subaudio_index(SubAudio::Ctcss(hz)),
                None => -2,
            }
        }
        RawTone::Dcs(raw) => {
            match radio::find_standard_dcs(raw, &settings::DCS_TABLE) {
                Some(code) => subaudio_index(SubAudio::Dcs {
                    code,
                    inverted: false,
                }),
                None => -2,
            }
        }
    }
}

#[inline(never)]
pub(super) extern "C" fn api_freq_scan_enable() {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().freq_scan_enable(syst);
}

#[inline(never)]
pub(super) extern "C" fn api_freq_scan_disable() {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().freq_scan_disable(syst);
}

#[inline(never)]
pub(super) extern "C" fn api_check_freq_scan() -> u32 {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().check_freq_scan(syst).unwrap_or(u32::MAX)
}

#[inline(never)]
pub(super) extern "C" fn api_correct_measured_freq_word(raw_word: u32) -> u32 {
    app_ref().radio.correct_measured_freq_word(raw_word)
}

#[inline(never)]
pub(super) extern "C" fn api_tune_search_candidate(freq_hz: u32, uhf_path: bool) {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut()
        .tune_search_candidate(syst, freq_hz, uhf_path);
}

#[inline(never)]
pub(super) extern "C" fn api_set_holds_rx(on: bool) {
    unsafe { APP_HOLDS_RX = on };
}

#[inline(never)]
pub(super) extern "C" fn api_set_af_out(on: bool) {
    let (app, syst) = (app_ref(), syst_ref());
    app.radio_mut().app_af_out(syst, on);
}

#[inline(never)]
pub(super) extern "C" fn api_set_agc_fix(rank: i8) {
    let (app, syst) = (app_ref(), syst_ref());
    let rank = if rank < 0 { None } else { Some(rank as u8) };
    app.radio_mut().set_agc_fix(syst, rank);
}
