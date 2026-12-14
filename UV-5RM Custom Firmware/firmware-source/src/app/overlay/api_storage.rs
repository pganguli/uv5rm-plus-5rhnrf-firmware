//! App API: SPI flash, channels, settings, side config, factory reset and app handoff.

use super::*;

#[inline(never)]
pub(super) extern "C" fn api_nor_read(addr: u32, buf: *mut u8, len: u32) -> bool {
    if buf.is_null() {
        return false;
    }
    let slice = unsafe { core::slice::from_raw_parts_mut(buf, len as usize) };
    app_ref().storage_mut().norflash.read_bytes(addr, slice);
    true
}

#[inline(never)]
pub(super) extern "C" fn api_nor_write(addr: u32, buf: *const u8, len: u32) -> bool {
    if buf.is_null() || addr < self::addr::OVERLAY_APP_ADDR {
        return false;
    }
    if addr < crate::drivers::norflash::PROTECTED_END
        && addr.saturating_add(len) > crate::drivers::norflash::USER_BASE
    {
        return false;
    }
    let slice = unsafe { core::slice::from_raw_parts(buf, len as usize) };
    app_ref().storage_mut().norflash.write_bytes(addr, slice);
    true
}

#[inline(never)]
pub(super) extern "C" fn api_nor_erase_sector(addr: u32) -> bool {
    if addr < self::addr::OVERLAY_APP_ADDR {
        return false;
    }
    if (crate::drivers::norflash::USER_BASE..crate::drivers::norflash::PROTECTED_END).contains(&addr) {
        return false;
    }
    app_ref().storage_mut().norflash.erase_sector(addr);
    true
}

#[inline(never)]
pub(super) extern "C" fn api_chan_read(num: u16, out: *mut u8, out_len: u16) -> bool {
    if out.is_null() || (out_len as u32) < addr::CHAN_SIZE {
        return false;
    }
    let storage = app_ref().storage_mut();
    if storage.is_channel_empty(num) {
        return false;
    }
    let bytes = storage.read_channel(num).to_bytes();
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    true
}

#[inline(never)]
pub(super) extern "C" fn api_settings_get(id: u16) -> u32 {
    let app = app_ref();
    let s = &app.settings;
    match id {
        0 => s.sql_level as u32,
        1 => s.tot_level as u32,
        2 => s.vox_switch as u32,
        3 => s.vox_level as u32,
        4 => s.beeps_switch as u32,
        5 => s.obs_lat as u32,
        6 => s.obs_lon as u32,
        7 => app.chip_id() as u32,
        _ => 0,
    }
}

#[inline(never)]
pub(super) extern "C" fn api_chan_write(num: u16, buf: *const u8, len: u16) -> bool {
    if buf.is_null()
        || num > super::super::MAX_CHANNEL_NUM
        || (len as u32) < addr::CHAN_SIZE
    {
        return false;
    }
    let bytes =
        unsafe { core::slice::from_raw_parts(buf, addr::CHAN_SIZE as usize) };
    let mut arr = [0u8; addr::CHAN_SIZE as usize];
    arr.copy_from_slice(bytes);
    let channel = crate::flash_map::Channel::from_bytes(&arr);
    let app = app_ref();
    app.storage_mut().write_channel_rmw(num, &channel);
    app.refresh_channel_display(num);
    true
}

#[inline(never)]
pub(super) extern "C" fn api_handoff_write(buf: *const u8, len: u16) -> bool {
    if buf.is_null() || len as usize > HANDOFF_SIZE {
        return false;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(
            buf,
            core::ptr::addr_of_mut!(APP_HANDOFF) as *mut u8,
            len as usize,
        );
        HANDOFF_LEN = len;
    }
    true
}

#[inline(never)]
pub(super) extern "C" fn api_handoff_read(buf: *mut u8, len: u16) -> u16 {
    if buf.is_null() {
        return 0;
    }
    let n = unsafe { HANDOFF_LEN }.min(len) as usize;
    unsafe {
        core::ptr::copy_nonoverlapping(
            core::ptr::addr_of!(APP_HANDOFF) as *const u8,
            buf,
            n,
        );
    }
    n as u16
}

#[inline(never)]
pub(super) extern "C" fn api_save_master_subaudio(code: u16, also_tx: bool) {
    let app = app_ref();
    let sub = subaudio_from_code(code);
    let m = app.master_index();
    app.sides[m].cfg.subaudio_rx = sub;
    if also_tx {
        app.sides[m].cfg.subaudio_tx = sub;
    }
    if matches!(app.sides[m].vfo_chan, ChVfoMode::Vfo) {
        app.save_vfo();
    }
}

#[inline(never)]
pub(super) extern "C" fn api_save_master_vfo(freq_hz: u32, subaudio_code: u16) {
    let app = app_ref();
    let sub = subaudio_from_code(subaudio_code);
    let m = app.master_index();
    let s = &mut app.sides[m];
    s.vfo_chan = ChVfoMode::Vfo;
    s.rx_freq_hz = freq_hz;
    s.cfg.subaudio_rx = sub;
    s.cfg.subaudio_tx = sub;
    s.refresh_cfg_freqs();
    app.save_vfo();
}

#[inline(never)]
pub(super) extern "C" fn api_settings_read(buf: *mut u8, len: u16) -> bool {
    if buf.is_null() || (len as usize) < SETTINGS_BYTES {
        return false;
    }
    let bytes = app_ref().settings.to_bytes();
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), buf, bytes.len()) };
    true
}

pub(super) fn settings_from_wire(
    buf: *const u8,
    len: u16,
) -> Option<crate::flash_map::Settings> {
    if buf.is_null() || (len as usize) < SETTINGS_BYTES {
        return None;
    }
    let bytes = unsafe { core::slice::from_raw_parts(buf, SETTINGS_BYTES) };
    let mut arr = [0u8; SETTINGS_BYTES];
    arr.copy_from_slice(bytes);
    Some(crate::flash_map::Settings::from_bytes(&arr))
}

#[inline(never)]
pub(super) extern "C" fn api_settings_preview(buf: *const u8, len: u16) -> bool {
    let Some(settings) = settings_from_wire(buf, len) else {
        return false;
    };
    let (app, syst) = (app_ref(), syst_ref());
    app.settings = settings;
    app.apply_settings_to_hw(syst);
    true
}

#[inline(never)]
pub(super) extern "C" fn api_settings_commit(buf: *const u8, len: u16) -> bool {
    if !api_settings_preview(buf, len) {
        return false;
    }
    let app = app_ref();
    let settings = app.settings;
    app.storage_mut().save_settings(&settings);
    true
}

#[inline(never)]
pub(super) extern "C" fn api_side_cfg_read(buf: *mut u8, len: u16) -> bool {
    if buf.is_null() || (len as usize) < SIDE_CFG_BYTES {
        return false;
    }
    let app = app_ref();
    let s = &app.sides[app.master_index()];
    let mut out = [0u8; SIDE_CFG_BYTES];
    out[0] = s.cfg.wide_band as u8;
    out[1] = power_to_raw(s.cfg.power);
    out[2..4]
        .copy_from_slice(&subaudio_to_code(s.cfg.subaudio_rx).to_le_bytes());
    out[4..6]
        .copy_from_slice(&subaudio_to_code(s.cfg.subaudio_tx).to_le_bytes());
    let (dir, offset) = s.shift_dir_offset();
    out[6] = dir;
    out[7..11].copy_from_slice(&offset.to_le_bytes());
    let ani: i16 = s.ani_target.map_or(-1, |t| t as i16);
    out[11..13].copy_from_slice(&ani.to_le_bytes());
    out[13] = s.freq_step;
    unsafe { core::ptr::copy_nonoverlapping(out.as_ptr(), buf, out.len()) };
    true
}

#[inline(never)]
pub(super) extern "C" fn api_side_cfg_write(buf: *const u8, len: u16) -> bool {
    if buf.is_null() || (len as usize) < SIDE_CFG_BYTES {
        return false;
    }
    let raw = unsafe { core::slice::from_raw_parts(buf, SIDE_CFG_BYTES) };
    let wide_band = raw[0] != 0;
    let power = power_from_raw(raw[1]);
    let subaudio_rx = subaudio_from_code(u16::from_le_bytes([raw[2], raw[3]]));
    let subaudio_tx = subaudio_from_code(u16::from_le_bytes([raw[4], raw[5]]));
    let dir = raw[6];
    let offset_hz = u32::from_le_bytes([raw[7], raw[8], raw[9], raw[10]]);
    let ani_raw = i16::from_le_bytes([raw[11], raw[12]]);
    let ani_target = (ani_raw >= 0).then_some(ani_raw as u8);
    let freq_step = raw[13];

    let (app, syst) = (app_ref(), syst_ref());
    let m = app.master_index();
    let s = &mut app.sides[m];
    s.cfg.wide_band = wide_band;
    s.cfg.power = power;
    s.cfg.subaudio_rx = subaudio_rx;
    s.cfg.subaudio_tx = subaudio_tx;
    s.ani_target = ani_target;
    s.freq_step = freq_step;
    match s.vfo_chan {
        ChVfoMode::Vfo => {
            s.freq_dir = dir;
            s.offset_hz = offset_hz;
        }
        ChVfoMode::Channel => {
            s.tx_freq_hz = match dir {
                1 => s.rx_freq_hz.saturating_add(offset_hz),
                2 => s.rx_freq_hz.saturating_sub(offset_hz),
                _ => s.rx_freq_hz,
            };
        }
    }
    app.commit_side_change(syst);
    true
}

#[inline(never)]
pub(super) extern "C" fn api_factory_reset() -> ! {
    app_ref().storage_mut().factory_reset();
    SCB::sys_reset();
}
