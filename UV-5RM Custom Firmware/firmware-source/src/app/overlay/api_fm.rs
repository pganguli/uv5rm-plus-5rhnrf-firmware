//! App API: the RDA5807 FM broadcast receiver.

use super::*;

#[inline(never)]
pub(super) extern "C" fn api_fm_tune_khz(freq_khz: u32) {
    let (app, syst) = (app_ref(), syst_ref());
    if unsafe { !FM_PARKED } {
        app.radio_mut().park_for_fm(syst);
        unsafe { FM_PARKED = true };
    }
    app.fm_radio_mut().tune_khz(syst, freq_khz);
}

#[inline(never)]
pub(super) extern "C" fn api_fm_seek(up: bool) {
    let (app, syst) = (app_ref(), syst_ref());
    app.fm_radio_mut().seek(syst, up);
}

#[inline(never)]
pub(super) extern "C" fn api_fm_status() -> u32 {
    let (app, syst) = (app_ref(), syst_ref());
    let (complete, seek_failed, is_station, rssi) =
        app.fm_radio_mut().status(syst);
    (complete as u32)
        | ((seek_failed as u32) << 1)
        | ((is_station as u32) << 2)
        | ((rssi as u32) << 8)
}

#[inline(never)]
pub(super) extern "C" fn api_fm_tuned_freq_khz() -> u32 {
    let (app, syst) = (app_ref(), syst_ref());
    app.fm_radio_mut().tuned_frequency_khz(syst)
}

#[inline(never)]
pub(super) extern "C" fn api_fm_power_off() {
    let (app, syst) = (app_ref(), syst_ref());
    app.fm_radio_mut().power_off(syst);
    app.sync_watching_to_master(syst);
    app.reset_key_idle();
    unsafe { FM_PARKED = false };
}

#[inline(never)]
pub(super) extern "C" fn api_fm_channels_load(buf: *mut u8, len: u16) -> bool {
    const N: usize = crate::flash_map::FM_CHANNEL_COUNT * 2;
    if buf.is_null() || (len as usize) < N {
        return false;
    }
    let storage = app_ref().storage_mut();
    let channels = storage.load_fm_channels().unwrap_or(
        [crate::flash_map::FM_CHANNEL_EMPTY;
            crate::flash_map::FM_CHANNEL_COUNT],
    );
    let slice = unsafe { core::slice::from_raw_parts_mut(buf, N) };
    for (pair, v) in slice.chunks_exact_mut(2).zip(channels.iter()) {
        pair.copy_from_slice(&v.to_le_bytes());
    }
    true
}

#[inline(never)]
pub(super) extern "C" fn api_fm_channels_save(buf: *const u8, len: u16) -> bool {
    const N: usize = crate::flash_map::FM_CHANNEL_COUNT * 2;
    if buf.is_null() || (len as usize) < N {
        return false;
    }
    let slice = unsafe { core::slice::from_raw_parts(buf, N) };
    let mut channels = [crate::flash_map::FM_CHANNEL_EMPTY;
        crate::flash_map::FM_CHANNEL_COUNT];
    for (slot, pair) in channels.iter_mut().zip(slice.chunks_exact(2)) {
        *slot = u16::from_le_bytes([pair[0], pair[1]]);
    }
    app_ref().storage_mut().save_fm_channels(&channels);
    true
}
