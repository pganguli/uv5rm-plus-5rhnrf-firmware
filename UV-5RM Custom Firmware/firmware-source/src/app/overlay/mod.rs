//! Overlay app runtime: loads an app from SPI flash into the RAM arena, calls it, handles faults; holds the `Api` table apps call.

use crate::ui::rounded_font::FONT_9X18;
use core::mem::MaybeUninit;

use bf5rh_abi::{
    Api, AppEntryFn, AppEvent, AppResult, ListRow, PackageHeader, ARENA_MAX,
    ARENA_SIZE, BUILD_HASH, HANDOFF_SIZE, MAGIC,
};
use cortex_m::peripheral::{SCB, SYST};
use embedded_graphics::mono_font::ascii::{FONT_5X8, FONT_6X10};
use embedded_graphics::mono_font::{MonoFont, MonoTextStyleBuilder};
use embedded_graphics::pixelcolor::{raw::RawU16, Rgb565};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, Line, PrimitiveStyle, Rectangle};
use embedded_graphics::text::Text;

use super::convert::{
    modulation_from_raw, power_from_raw, power_to_raw, subaudio_from_code,
    subaudio_from_index, subaudio_index, subaudio_to_code,
};
use super::{settings, App, ChVfoMode, Mode};
use crate::device::keypad::KeyEvent;
use crate::device::radio::{self, RawTone, SubAudio};
use crate::drivers::st7735::{St7735, HEIGHT, WIDTH};
use crate::flash_map::addr;
use crate::ui::{draw_list as draw_list_widget, Cache, ListSource};

mod api_draw;
mod api_fm;
mod api_radio;
mod api_storage;
mod api_system;
use api_draw::*;
use api_fm::*;
use api_radio::*;
use api_storage::*;
use api_system::*;

pub(crate) const SLOT_COUNT: u8 = addr::OVERLAY_SLOT_COUNT;

/// 8-byte alignment
/// a segment's `.bss` starts wherever the arena does, and an app doing `f64`
/// maths puts doubles there. A bare `[u8; N]` has alignment 1, so without this
/// the arena would drift a byte at a time as the firmware's own `.bss` changes.
#[repr(C, align(8))]
struct Arena([u8; ARENA_SIZE]);

#[link_section = ".uninit.OVERLAY_ARENA"]
static mut ARENA: MaybeUninit<Arena> = MaybeUninit::uninit();

unsafe extern "C" {
    /// start of the stack region; the arena must end exactly here
    static __sheap: u32;
}

/// Stack that must still be free below SP once an oversized segment has taken
/// its extension. The loader's own callees (the NOR read) live in it, and so
/// does the whole compute call the segment makes from `Enter`.
const OVERSIZE_HEADROOM: usize = 1024;

const CANARY: u32 = 0x5A43_414E;
const CANARY_WORDS: usize = 4;

/// Bytes an oversized segment took above [`ARENA_SIZE`]; 0 when the resident
/// segment fits the plain arena.
static mut ARENA_EXT: usize = 0;

/// `Fault` codes the loader raises for itself; kept far from the line numbers
/// an app passes to `app_fault`.
const FAULT_OVERSIZE_RESIDENT: u32 = 0xE000_0001;
const FAULT_OVERSIZE_CONTINUE: u32 = 0xE000_0002;
const FAULT_STACK_CANARY: u32 = 0xE000_0003;

static mut NEEDS_FULL_CLEAR: bool = false;

/// context available in [`call`]
struct Ctx {
    app: *mut App<'static>,
    syst: *mut SYST,

    /// null ptr in non Draw event
    lcd: *mut St7735<'static>,
}

static mut CTX: Option<Ctx> = None;
static mut LOADED_ENTRY: Option<AppEntryFn> = None;

fn ctx() -> &'static mut Ctx {
    unsafe {
        (*core::ptr::addr_of_mut!(CTX))
            .as_mut()
            .expect("overlay api called with no active dispatch")
    }
}

fn app_ref() -> &'static mut App<'static> {
    unsafe { &mut *ctx().app }
}

fn syst_ref() -> &'static mut SYST {
    unsafe { &mut *ctx().syst }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

enum LoadError {
    BadMagic,
    BadHash,
    BadSegment,
    TooBig,
    BadCrc,

    /// oversized segment refused: SP was already too low, or the arena does
    /// not actually butt up against the stack
    NoStack,
}

fn load_err_code(e: &LoadError) -> u8 {
    match e {
        LoadError::BadMagic => 1,
        LoadError::BadHash => 2,
        LoadError::BadSegment => 3,
        LoadError::TooBig => 4,
        LoadError::BadCrc => 5,
        LoadError::NoStack => 6,
    }
}

/// Last segment-load failure, shown by the launcher so a silent refusal is not
/// mistaken for a hang. 0 = none.
static mut LAST_LOAD_ERR: u8 = 0;

pub(crate) fn take_load_err() -> u8 {
    let v = unsafe { LAST_LOAD_ERR };
    unsafe { LAST_LOAD_ERR = 0 };
    v
}

fn arena_ptr() -> *mut u8 {
    unsafe { (*core::ptr::addr_of_mut!(ARENA)).as_mut_ptr() as *mut u8 }
}

/// Compile-time proof that the arena can hold a `f64` at offset 0.
const _: () = assert!(core::mem::align_of::<Arena>() >= 8);

fn sp_now() -> usize {
    let sp: usize;
    unsafe {
        core::arch::asm!(
            "mov {}, sp",
            out(reg) sp,
            options(nomem, nostack, preserves_flags)
        );
    }
    sp
}

/// First word above an oversized segment's top, rounded up to 4.
fn canary_at(ext: usize) -> *mut u32 {
    let top = arena_ptr() as usize + ARENA_SIZE + ext;
    ((top + 3) & !3) as *mut u32
}

fn write_canary(ext: usize) {
    let p = canary_at(ext);
    for i in 0..CANARY_WORDS {
        unsafe { p.add(i).write_volatile(CANARY) };
    }
}

fn canary_intact(ext: usize) -> bool {
    let p = canary_at(ext);
    (0..CANARY_WORDS).all(|i| unsafe { p.add(i).read_volatile() } == CANARY)
}

fn peek_header(app: &mut App, slot: u8) -> PackageHeader {
    let mut hdr_buf = [0u8; PackageHeader::SIZE];
    app.storage_mut()
        .norflash
        .read_bytes(addr::overlay_slot_addr(slot), &mut hdr_buf);
    PackageHeader::from_bytes(&hdr_buf)
}

pub(crate) fn slot_valid(app: &mut App, slot: u8) -> bool {
    let hdr = peek_header(app, slot);
    hdr.magic == MAGIC
        && hdr.build_hash == BUILD_HASH
        && hdr.segment(0).is_some()
}

pub(crate) fn slot_name(app: &mut App, slot: u8, w: &mut dyn core::fmt::Write) {
    if !slot_valid(app, slot) {
        let _ = w.write_str("EMPTY");
        return;
    }
    let hdr = peek_header(app, slot);
    let _ = w.write_str(hdr.name_str());
}

/// Load segment `seg` of the package in `slot` into the arena. Every segment
/// links against the same arena address, so this overwrites whatever segment
/// was resident.
fn load_segment(
    app: &mut App,
    slot: u8,
    seg: u8,
) -> Result<AppEntryFn, LoadError> {
    let base = addr::overlay_slot_addr(slot);
    let hdr = peek_header(app, slot);

    if hdr.magic != MAGIC {
        return Err(LoadError::BadMagic);
    }
    if hdr.build_hash != BUILD_HASH {
        return Err(LoadError::BadHash);
    }
    let seg = *hdr.segment(seg).ok_or(LoadError::BadSegment)?;

    let image_len = seg.image_len as usize;
    let bss_len = seg.bss_len as usize;
    let total = image_len.saturating_add(bss_len);
    if total > ARENA_MAX
        || seg.offset as u32 + seg.image_len > addr::OVERLAY_SLOT_SIZE
    {
        return Err(LoadError::TooBig);
    }

    let arena_ptr = arena_ptr();
    let ext = total.saturating_sub(ARENA_SIZE);

    // The extension is the bottom of the stack, so admit it only after proving
    // the stack is not there yet, and leave a canary to catch it if
    // it comes down anyway. Refusing is the whole point: an oversized segment
    // that is loaded without the room does not fail visibly, it randomly
    // corrupts whatever frame it lands on.
    unsafe { ARENA_EXT = 0 };
    if ext > 0 {
        if arena_ptr as usize + ARENA_SIZE != &raw const __sheap as usize {
            return Err(LoadError::NoStack);
        }
        let guard = canary_at(ext) as usize + CANARY_WORDS * 4;
        if sp_now() < guard + OVERSIZE_HEADROOM {
            return Err(LoadError::NoStack);
        }
        write_canary(ext);
    }

    let image =
        unsafe { core::slice::from_raw_parts_mut(arena_ptr, image_len) };
    app.storage_mut()
        .norflash
        .read_bytes(base + seg.offset, image);

    if crc32(image) != seg.crc32 {
        return Err(LoadError::BadCrc);
    }

    if bss_len > 0 {
        unsafe { core::ptr::write_bytes(arena_ptr.add(image_len), 0, bss_len) };
    }

    // The NOR read and the bss clear both ran with the stack right above the
    // extension, so check before trusting it.
    if ext > 0 {
        if !canary_intact(ext) {
            return Err(LoadError::NoStack);
        }
        unsafe { ARENA_EXT = ext };
    }

    cortex_m::asm::dsb();
    cortex_m::asm::isb();

    // Thumb function pointer LSB must set 1。
    let entry_addr = (arena_ptr as u32 + seg.entry_off) | 1;
    let entry: AppEntryFn = unsafe {
        core::mem::transmute::<*const (), AppEntryFn>(entry_addr as *const ())
    };
    Ok(entry)
}

fn call(
    app: &mut App,
    syst: &mut SYST,
    lcd: *mut St7735<'static>,
    ev: AppEvent,
) -> AppResult {
    let entry = match unsafe { LOADED_ENTRY } {
        Some(e) => e,
        None => return AppResult::Fault(0),
    };
    // An oversized segment aliases the stack, so the main loop must never run
    // while it is resident. `enter_call` enforces that it chains straight out
    // of `Enter`; this is the backstop if it somehow did not.
    if unsafe { ARENA_EXT } > 0 && !matches!(ev, AppEvent::Enter) {
        return AppResult::Fault(FAULT_OVERSIZE_RESIDENT);
    }
    unsafe {
        CTX = Some(Ctx {
            app: app as *mut App<'_> as *mut App<'static>,
            syst: syst as *mut SYST,
            lcd,
        });
    }
    let result = entry(&API, ev);
    unsafe {
        CTX = None;
    }
    result
}

/// `Enter` for a freshly loaded segment, plus the two checks that make a
/// stack-aliasing extension safe: the canary above the extension has to
/// survive, and an oversized segment has to be gone by the time this returns.
fn enter_call(app: &mut App, syst: &mut SYST) -> AppResult {
    let result = call(app, syst, core::ptr::null_mut(), AppEvent::Enter);
    let ext = unsafe { ARENA_EXT };
    if ext == 0 {
        return result;
    }
    if !canary_intact(ext) {
        return AppResult::Fault(FAULT_STACK_CANARY);
    }
    match result {
        AppResult::Continue => AppResult::Fault(FAULT_OVERSIZE_CONTINUE),
        other => other,
    }
}

/// A segment switch re-enters the loader from inside a dispatch, so bound the
/// hops: a segment that chains straight out of its own `Enter` would otherwise
/// spin forever.
const MAX_CHAIN_HOPS: u8 = 4;

/// Set while an app opened from a side key is running, so leaving it returns
/// to the main screen instead of the MENU list. AR-5RM build only for now:
/// the UV-5RM image has under 100 bytes of flash to spare.
static mut FROM_STANDBY: bool = false;

/// Opens the first app whose package name is `name`, as a side key does.
pub(crate) fn enter_named(app: &mut App, syst: &mut SYST, name: &str) {
    let want = name.as_bytes();
    for slot in 0..SLOT_COUNT {
        // `enter` checks the rest of the header; this only has to find it.
        let hdr = peek_header(app, slot);
        if hdr.magic == MAGIC
            && hdr.name.starts_with(want)
            && hdr.name.get(want.len()).is_none_or(|&b| b == 0)
        {
            unsafe { FROM_STANDBY = true };
            enter(app, syst, slot);
            if !matches!(app.mode, Mode::External(_)) {
                unsafe { FROM_STANDBY = false }; // failed to load, or left already
            }
            return;
        }
    }
}

/// An app that owned the radio (a satellite tracker parks it on a Doppler-
/// corrected satellite frequency) must not leave it there, and must not leave
/// it keyed, so put the master VFO back on air unconditionally.
fn leave_app(app: &mut App, syst: &mut SYST) {
    unsafe {
        LOADED_ENTRY = None;
        HANDOFF_LEN = 0;
        ARENA_EXT = 0;
    }
    app.mode = Mode::AppMenu;
    if unsafe { FROM_STANDBY } {
        unsafe { FROM_STANDBY = false };
        app.mode = Mode::Standby;
    }
    unsafe {
        APP_TX_ENABLED = false;
        APP_HOLDS_RX = false;
        APP_BACKLIGHT_HOLD = false;
    }
    if app.is_transmitting() {
        app.set_ptt(syst, false);
    }
    app.sync_watching_to_master(syst);
    app.reset_key_idle();
}

fn handle_result(app: &mut App, syst: &mut SYST, result: AppResult) {
    let mut result = result;
    let mut hops = 0u8;
    loop {
        let seg = match result {
            AppResult::Continue => return,
            AppResult::Exit | AppResult::Fault(_) => {
                leave_app(app, syst);
                return;
            }
            AppResult::Chain(seg) => seg,
        };

        hops += 1;
        let slot = match app.mode {
            Mode::External(slot) if hops <= MAX_CHAIN_HOPS => slot,
            _ => {
                leave_app(app, syst);
                return;
            }
        };

        if app_holds_rx() {
            app.radio_mut().stop_for_app(syst);
        }

        match load_segment(app, slot, seg) {
            Ok(entry) => unsafe {
                LOADED_ENTRY = Some(entry);
                NEEDS_FULL_CLEAR = true;
                LIST_CACHE = None;
                // Per segment, not per app: the tracking segment may key the
                // transmitter, the editor it chains back to may not.
                APP_TX_ENABLED = false;
                APP_HOLDS_RX = false;
                APP_BACKLIGHT_HOLD = false;
            },
            Err(e) => {
                unsafe { LAST_LOAD_ERR = load_err_code(&e) };
                leave_app(app, syst);
                return;
            }
        }
        // deliberately keeps HANDOFF: that is how segments talk to each other
        result = enter_call(app, syst);
    }
}

pub(crate) fn enter(app: &mut App, syst: &mut SYST, slot: u8) {
    match load_segment(app, slot, 0) {
        Ok(entry) => {
            unsafe {
                LOADED_ENTRY = Some(entry);
                NEEDS_FULL_CLEAR = true;

                LIST_CACHE = None;
                HANDOFF_LEN = 0;
                APP_TX_ENABLED = false;
                APP_HOLDS_RX = false;
                APP_BACKLIGHT_HOLD = false;
            }
            app.mode = Mode::External(slot);

            // stop standby
            app.radio_mut().stop_for_app(syst);
            let result = enter_call(app, syst);
            handle_result(app, syst, result);
        }
        Err(e) => {
            unsafe { LAST_LOAD_ERR = load_err_code(&e) };
        }
    }
}

pub(crate) fn dispatch_key(app: &mut App, syst: &mut SYST, ev: KeyEvent) {
    let event = AppEvent::Key {
        id: ev.key as u8,
        kind: ev.kind as u8,
    };
    let result = call(app, syst, core::ptr::null_mut(), event);
    handle_result(app, syst, result);
}

pub(crate) fn tick(app: &mut App, syst: &mut SYST, dt_100us: u32) {
    let result = call(
        app,
        syst,
        core::ptr::null_mut(),
        AppEvent::Tick { dt_100us },
    );
    handle_result(app, syst, result);
}

pub(crate) fn draw(lcd: &mut St7735<'_>, app: &mut App, syst: &mut SYST) {
    let needs_clear =
        unsafe { core::ptr::read(core::ptr::addr_of!(NEEDS_FULL_CLEAR)) };
    if needs_clear {
        unsafe { NEEDS_FULL_CLEAR = false };
        Rectangle::new(Point::zero(), Size::new(WIDTH as u32, HEIGHT as u32))
            .into_styled(PrimitiveStyle::with_fill(Rgb565::BLACK))
            .draw(lcd)
            .ok();
    }

    let lcd_ptr = lcd as *mut St7735<'_> as *mut St7735<'static>;
    let result = call(app, syst, lcd_ptr, AppEvent::Draw);
    handle_result(app, syst, result);
}

static mut FM_PARKED: bool = false;

static mut LIST_CACHE: Option<Cache> = None;

struct BufferListSource<'a> {
    rows: &'a [ListRow],
    window_start: usize,
    total: usize,
}

impl<'a> BufferListSource<'a> {
    fn window_row(&self, index: usize) -> Option<&'a ListRow> {
        if index < self.window_start {
            return None;
        }
        self.rows.get(index - self.window_start)
    }
}

impl<'a> ListSource for BufferListSource<'a> {
    fn row_count(&mut self) -> usize {
        self.total
    }

    fn label(&mut self, index: usize, w: &mut dyn core::fmt::Write) {
        if let Some(row) = self.window_row(index) {
            let end = row
                .label
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(row.label.len());
            if let Ok(s) = core::str::from_utf8(&row.label[..end]) {
                let _ = w.write_str(s);
            }
        }
    }

    fn value(&mut self, index: usize, w: &mut dyn core::fmt::Write) -> bool {
        if let Some(row) = self.window_row(index) {
            if row.has_value {
                let end = row
                    .value
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(row.value.len());
                if let Ok(s) = core::str::from_utf8(&row.value[..end]) {
                    let _ = w.write_str(s);
                }
                return true;
            }
        }
        false
    }

    fn cursor(&mut self, index: usize) -> Option<usize> {
        match self.window_row(index) {
            Some(row) if row.cursor >= 0 => Some(row.cursor as usize),
            _ => None,
        }
    }
}

// Firmware-owned, so it outlives the arena across a segment switch.
static mut APP_HANDOFF: [u8; HANDOFF_SIZE] = [0; HANDOFF_SIZE];
static mut HANDOFF_LEN: u16 = 0;

/// Opt-in TX permission for the loaded app; see `Api::set_tx_enabled`.
static mut APP_TX_ENABLED: bool = false;

pub(super) fn tx_enabled() -> bool {
    unsafe { core::ptr::read(core::ptr::addr_of!(APP_TX_ENABLED)) }
}

static mut APP_HOLDS_RX: bool = false;
static mut APP_BACKLIGHT_HOLD: bool = false;

pub(crate) fn app_holds_rx() -> bool {
    unsafe { core::ptr::read(core::ptr::addr_of!(APP_HOLDS_RX)) }
}

pub(crate) fn backlight_hold() -> bool {
    unsafe { core::ptr::read(core::ptr::addr_of!(APP_BACKLIGHT_HOLD)) }
}

const SETTINGS_BYTES: usize = crate::flash_map::SETTINGS_BYTES;

const SIDE_CFG_BYTES: usize = 14;

static API: Api = Api {
    uptime_100us: api_uptime_100us,
    delay_ms: api_delay_ms,
    fill_rect: api_fill_rect,
    blit: api_blit,
    draw_text: api_draw_text,
    draw_line: api_draw_line,
    draw_circle: api_draw_circle,
    set_rx_freq: api_set_rx_freq,
    set_tx_freq: api_set_tx_freq,
    set_ptt: api_set_ptt,
    read_rssi: api_read_rssi,
    set_modulation: api_set_modulation,
    set_power: api_set_power,
    set_subaudio_tx: api_set_subaudio_tx,
    set_subaudio_rx: api_set_subaudio_rx,
    fm_tune_khz: api_fm_tune_khz,
    fm_seek: api_fm_seek,
    fm_status: api_fm_status,
    fm_tuned_freq_khz: api_fm_tuned_freq_khz,
    fm_power_off: api_fm_power_off,
    fm_channels_load: api_fm_channels_load,
    fm_channels_save: api_fm_channels_save,
    tone_on: api_tone_on,
    tone_off: api_tone_off,
    set_speaker: api_set_speaker,
    read_mic_level: api_read_mic_level,
    nor_read: api_nor_read,
    nor_write: api_nor_write,
    nor_erase_sector: api_nor_erase_sector,
    fmt_u32: api_fmt_u32,
    fmt_freq: api_fmt_freq,
    chan_read: api_chan_read,
    settings_get: api_settings_get,
    app_fault: api_app_fault,
    chan_write: api_chan_write,
    get_master_freq: api_get_master_freq,
    draw_list: api_draw_list,
    subaudio_index_of_code: api_subaudio_index_of_code,
    subaudio_code_of_index: api_subaudio_code_of_index,
    subaudio_format: api_subaudio_format,
    handoff_write: api_handoff_write,
    handoff_read: api_handoff_read,
    set_bandwidth: api_set_bandwidth,
    set_sql_level: api_set_sql_level,
    set_monitor: api_set_monitor,
    enter_rx: api_enter_rx,
    retune_rx: api_retune_rx,
    read_rf_gains: api_read_rf_gains,
    adjust_rf_gain: api_adjust_rf_gain,
    tx_state: api_tx_state,
    set_tx_enabled: api_set_tx_enabled,
    utc_get: api_utc_get,
    utc_set: api_utc_set,
    set_backlight_hold: api_set_backlight_hold,
    get_master_wide: api_get_master_wide,
    squelch_open: api_squelch_open,
    set_subaudio_scan_filter: api_set_subaudio_scan_filter,
    detect_subaudio: api_detect_subaudio,
    save_master_subaudio: api_save_master_subaudio,
    freq_scan_enable: api_freq_scan_enable,
    freq_scan_disable: api_freq_scan_disable,
    check_freq_scan: api_check_freq_scan,
    correct_measured_freq_word: api_correct_measured_freq_word,
    tune_search_candidate: api_tune_search_candidate,
    save_master_vfo: api_save_master_vfo,
    settings_read: api_settings_read,
    settings_preview: api_settings_preview,
    settings_commit: api_settings_commit,
    side_cfg_read: api_side_cfg_read,
    side_cfg_write: api_side_cfg_write,
    factory_reset: api_factory_reset,
    battery_raw12_avg: api_battery_raw12_avg,
    set_holds_rx: api_set_holds_rx,
    set_af_out: api_set_af_out,
    set_agc_fix: api_set_agc_fix,
};
