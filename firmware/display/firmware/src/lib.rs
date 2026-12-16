//! The Rusty Buddy firmware, minus the hardware drivers: the serial protocol, link and
//! power state, the live bridge to the app, touch handling and the settings. Built as a
//! static library for the ESP32-S3; firmware/src/main.cpp is the thin C++ layer around
//! it (LovyanGFX for the panel and touch, the USB serial port, Preferences) and calls
//! `rb_setup` once and `rb_loop` forever.
//!
//! Power: the screen stays on while a PC is on the other end of the USB cable. It goes
//! dark when the app says so (PC shuts down or sleeps, or an option the user turned on)
//! or when the USB host stops talking (PC off or asleep, USB port still powered). An
//! app that is merely silent (closed, crashed, updating) only changes the status line.
//! A tap on the dark screen shows it for a few seconds.
#![no_std]
#![allow(clippy::missing_safety_doc)]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use core::ffi::{CStr, c_char, c_void};

use rb_ui::app::{HOOKS, Hooks, LinkState, st};
use rb_ui::lv::*;
use rb_ui::proto::{self, Msg};
use rb_ui::state::{FuelSort, Lang};
use rb_ui::{api, map};

// ------------------------------------------------------------------ host --

/// What the C++ layer provides. Filled in by main.cpp; every pointer is set.
#[repr(C)]
pub struct Host {
    pub version: *const c_char,
    pub protocol: i32,
    pub millis: unsafe extern "C" fn() -> u32,
    pub delay: unsafe extern "C" fn(u32),
    pub random: unsafe extern "C" fn() -> u32,
    pub restart: unsafe extern "C" fn(),
    /// Allocations: any memory, internal DMA memory (display buffers), PSRAM.
    pub alloc: unsafe extern "C" fn(usize, usize) -> *mut c_void,
    pub alloc_dma: unsafe extern "C" fn(usize) -> *mut c_void,
    pub alloc_psram: unsafe extern "C" fn(usize) -> *mut c_void,
    pub free: unsafe extern "C" fn(*mut c_void),
    /// USB serial: reads what is there (never blocks), writes what fits.
    pub serial_read: unsafe extern "C" fn(*mut u8, i32) -> i32,
    pub serial_write: unsafe extern "C" fn(*const u8, i32) -> i32,
    pub serial_open: unsafe extern "C" fn() -> bool,
    pub serial_flush: unsafe extern "C" fn(),
    pub serial_tx_timeout: unsafe extern "C" fn(u32),
    pub usb_plugged: unsafe extern "C" fn() -> bool,
    /// Panel and touch.
    pub set_rotation: unsafe extern "C" fn(i32),
    pub width: unsafe extern "C" fn() -> i32,
    pub height: unsafe extern "C" fn() -> i32,
    pub push: unsafe extern "C" fn(i32, i32, i32, i32, *const u16),
    pub brightness: unsafe extern "C" fn(i32),
    pub panel_sleep: unsafe extern "C" fn(bool),
    pub touch: unsafe extern "C" fn(*mut i32, *mut i32) -> bool,
    pub touch_raw: unsafe extern "C" fn(*mut i32, *mut i32) -> i32,
    /// Settings in flash. `kind`: 0 = u8, 1 = u32, 2 = bool (as stored by older firmware).
    pub pref_get: unsafe extern "C" fn(*const c_char, i32, u32) -> u32,
    pub pref_set: unsafe extern "C" fn(*const c_char, i32, u32),
}

static HOST: G<Option<&'static Host>> = G::new(None);

fn host() -> &'static Host {
    HOST.get().expect("rb_setup first")
}

fn millis() -> u32 {
    unsafe { (host().millis)() }
}

fn delay(ms: u32) {
    unsafe { (host().delay)(ms) }
}

struct HostAlloc;

unsafe impl GlobalAlloc for HostAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe { (host().alloc)(l.size(), l.align()) as *mut u8 }
    }
    unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
        unsafe { (host().free)(p as *mut c_void) }
    }
}

#[global_allocator]
static ALLOC: HostAlloc = HostAlloc;

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // Say what happened (the app logs unknown lines), then start over.
    let msg = alloc::format!(
        "{{\"t\":\"panic\",\"msg\":\"{}\"}}\n",
        info.to_string_lossy()
    );
    if HOST.get().is_some() {
        write_all(msg.as_bytes());
        delay(50);
        unsafe { (host().restart)() };
    }
    loop {}
}

trait Lossy {
    fn to_string_lossy(&self) -> String;
}
impl Lossy for core::panic::PanicInfo<'_> {
    fn to_string_lossy(&self) -> String {
        alloc::format!("{}", self.message()).replace(['"', '\\', '\n'], " ")
    }
}

// ------------------------------------------------------------- settings --

const U8: i32 = 0;
const U32: i32 = 1;
const BOOL: i32 = 2;

fn pref_get(key: &CStr, kind: i32, def: u32) -> u32 {
    unsafe { (host().pref_get)(key.as_ptr(), kind, def) }
}

fn pref_set(key: &CStr, kind: i32, v: u32) {
    unsafe { (host().pref_set)(key.as_ptr(), kind, v) }
}

struct Fw {
    brightness: i32,
    timeout_s: u32,
    /// 1 = landscape, USB on the left.
    rotation: i32,
    /// Red dot and coordinates; set by the app, not persisted.
    touch_debug: bool,
    /// Has talked to the app at least once (persisted).
    paired: bool,

    host_ever_seen: bool,
    host_says_off: bool,
    last_host_ms: u32,
    peek_until_ms: u32,
    current_bri: i32,
    panel_asleep: bool,
    link: LinkState,
    swallow_touch: bool,
    usb_present: bool,
    usb_seen_ms: u32,
    last_tick: u32,
    slow_last: u32,

    rx: Vec<u8>,
    rx_overflow: bool,
    touch_down: bool,
    touch_down_since: u32,
    vtap: (i32, i32),
    vtap_until: u32,
    dbg_dot: Obj,
    dbg_label: Obj,
    dbg_was: bool,

    // live bridge
    shadow: *mut u16,
    w: i32,
    h: i32,
    dirty: (i32, i32, i32, i32),
    mirror_until: u32,
    mirror_last: u32,
}

static FW: G<Fw> = G::new(Fw {
    brightness: 170,
    timeout_s: 120,
    rotation: 1,
    touch_debug: false,
    paired: false,
    host_ever_seen: false,
    host_says_off: false,
    last_host_ms: 0,
    peek_until_ms: 0,
    current_bri: 0,
    panel_asleep: false,
    link: LinkState::Waiting,
    swallow_touch: false,
    usb_present: false,
    usb_seen_ms: 0,
    last_tick: 0,
    slow_last: 0,
    rx: Vec::new(),
    rx_overflow: false,
    touch_down: false,
    touch_down_since: 0,
    vtap: (0, 0),
    vtap_until: 0,
    dbg_dot: core::ptr::null_mut(),
    dbg_label: core::ptr::null_mut(),
    dbg_was: false,
    shadow: core::ptr::null_mut(),
    w: 0,
    h: 0,
    dirty: (0, 0, -1, -1),
    mirror_until: 0,
    mirror_last: 0,
});

fn fw() -> &'static mut Fw {
    FW.get()
}

/// `until` is still ahead of now (wrap-safe).
fn ahead(until: u32) -> bool {
    until != 0 && (until.wrapping_sub(millis()) as i32) > 0
}

// ----------------------------------------------------------------- power --

const BOOT_GRACE_MS: u32 = 5 * 60 * 1000; // show the welcome screen this long
const PEEK_MS: u32 = 20 * 1000;
/// Without the app the screen shows setup help; give people time to scan the QR code.
const PEEK_SETUP_MS: u32 = 90 * 1000;
/// The USB host sends a start-of-frame every millisecond while the PC is running; a PC
/// that is off or asleep stops (even when the port keeps supplying power).
const USB_GONE_MS: u32 = 3000;

fn peek_ms() -> u32 {
    if fw().host_ever_seen {
        PEEK_MS
    } else {
        PEEK_SETUP_MS
    }
}

fn host_alive() -> bool {
    let f = fw();
    f.host_ever_seen && millis().wrapping_sub(f.last_host_ms) < f.timeout_s * 1000
}

fn update_usb() {
    let f = fw();
    if unsafe { (host().usb_plugged)() } {
        if !f.usb_present && f.host_says_off {
            // The PC is back (after a shutdown or sleep): light up until the app says otherwise.
            f.host_says_off = false;
        }
        f.usb_present = true;
        f.usb_seen_ms = millis();
    } else if f.usb_present && millis().wrapping_sub(f.usb_seen_ms) > USB_GONE_MS {
        f.usb_present = false;
    }
}

fn screen_should_be_on() -> bool {
    let f = fw();
    if ahead(f.peek_until_ms) {
        return true;
    }
    if !f.usb_present {
        return !f.host_ever_seen && millis() < BOOT_GRACE_MS; // power bank, charger, PC off
    }
    !f.host_says_off
}

fn set_link(s: LinkState) {
    let f = fw();
    if s == f.link {
        return;
    }
    f.link = s;
    api::set_link(s);
}

fn update_power() {
    update_usb();
    let f = fw();
    if f.host_ever_seen {
        set_link(if f.host_says_off {
            LinkState::PcSleeping
        } else if host_alive() {
            LinkState::Connected
        } else {
            LinkState::Lost
        });
    }
    let target = if screen_should_be_on() {
        f.brightness
    } else {
        0
    };
    if target > 0 && f.panel_asleep {
        unsafe { (host().panel_sleep)(false) };
        delay(120); // the ILI9341 needs 120 ms after SLPOUT before it takes pixels
        f.panel_asleep = false;
        invalidate(active_screen());
    }
    if f.current_bri != target {
        // Gentle fade, ~0.5 s for a full sweep at a 5 ms loop.
        let step = ((target - f.current_bri).abs() / 12).max(1);
        f.current_bri += if target > f.current_bri { step } else { -step };
        if (target - f.current_bri).abs() < step {
            f.current_bri = target;
        }
        unsafe { (host().brightness)(f.current_bri) };
    }
    if target == 0 && f.current_bri == 0 && !f.panel_asleep {
        unsafe { (host().panel_sleep)(true) };
        f.panel_asleep = true;
    }
}

fn heard_from_host() {
    let f = fw();
    f.host_ever_seen = true;
    f.last_host_ms = millis();
}

// ---------------------------------------------------------------- serial --

/// Writes everything or gives up after a moment (no app reading).
fn write_all(mut p: &[u8]) -> bool {
    let deadline = millis().wrapping_add(300);
    while !p.is_empty() {
        let k = unsafe { (host().serial_write)(p.as_ptr(), p.len() as i32) }.max(0) as usize;
        p = &p[k..];
        if k == 0 {
            if !ahead(deadline) {
                return false;
            }
            delay(1);
        }
    }
    true
}

fn send(line: &str) {
    if unsafe { (host().serial_open)() } {
        // Like Serial.print with a TX timeout of 0: what does not fit is dropped.
        unsafe { (host().serial_write)(line.as_ptr(), line.len() as i32) };
    }
}

fn send_hello() {
    let f = fw();
    let ver = unsafe { CStr::from_ptr(host().version) }
        .to_str()
        .unwrap_or("?");
    send(&proto::hello(&proto::HelloInfo {
        ver,
        proto: host().protocol,
        w: f.w,
        h: f.h,
        rot: f.rotation,
        bri: f.brightness,
        timeout: f.timeout_s as i32,
        lang: st().lang,
        left: st().show_left,
        dbg: f.touch_debug,
        theme: rb_ui::pal::t().id,
    }));
}

fn apply_cfg(c: proto::Cfg) {
    let f = fw();
    let mut restart = false;
    if let Some(b) = c.bri {
        f.brightness = b.clamp(8, 255);
        pref_set(c"bri", U8, f.brightness as u32);
    }
    if let Some(t) = c.timeout {
        f.timeout_s = t.clamp(15, 3600) as u32;
        pref_set(c"timeout", U32, f.timeout_s);
    }
    if let Some(r) = c.rot {
        let r = r & 3;
        if r != f.rotation {
            pref_set(c"rot", U8, r as u32);
            restart = true;
        }
    }
    if let Some(d) = c.dbg {
        f.touch_debug = d;
    }
    if let Some(left) = c.left
        && left != st().show_left
    {
        st().show_left = left;
        pref_set(c"left", BOOL, left as u32);
        if st().have_data {
            api::on_state();
        }
    }
    if let Some(l) = c.lang
        && l != st().lang
    {
        pref_set(c"lang", U8, l as u32);
        restart = true;
    }
    if let Some(th) = c.theme
        && th != rb_ui::pal::index()
    {
        pref_set(c"theme", U8, th as u32);
        restart = true;
    }
    if restart {
        // Layout and static texts are built once; a reboot is the simplest correct rebuild.
        unsafe { (host().serial_flush)() };
        delay(50);
        unsafe { (host().restart)() };
    }
}

fn handle_line(line: &str) {
    let Some(msg) = proto::apply(line, st(), millis()) else {
        return;
    };
    heard_from_host();
    let f = fw();
    match msg {
        Msg::Hello => {
            // A (re)connecting app starts from "on"; it sends "power" right after if needed.
            f.host_says_off = false;
            if !f.paired {
                f.paired = true;
                pref_set(c"paired", BOOL, 1);
            }
            send_hello();
        }
        // Heartbeats keep the link alive but never override a "power off".
        Msg::State => api::on_state(),
        Msg::Ping => {}
        Msg::Power(on) => {
            f.host_says_off = !on;
            f.peek_until_ms = 0;
        }
        Msg::Fuel => api::on_fuel(),
        Msg::Time => api::on_time(),
        Msg::Map(m) => map::on_map(&map::MapAnswer {
            id: &m.id,
            err: &m.err,
            hx: m.hx,
            hy: m.hy,
            sx: m.sx,
            sy: m.sy,
            mpx: m.mpx,
            lines: &m.lines,
        }),
        Msg::Mirror(on) => {
            // The whole screen with every renewal (every 3 s): a new viewer gets it at
            // once, and a band lost on the way heals by itself.
            if on {
                mark_dirty(0, 0, f.w - 1, f.h - 1);
            }
            f.mirror_until = if on { millis().wrapping_add(10_000) } else { 0 };
        }
        Msg::Tap(x, y) => {
            f.vtap = (x, y);
            f.vtap_until = millis().wrapping_add(120);
        }
        Msg::Cfg(c) => apply_cfg(c),
    }
}

/// A station map is the longest message.
const RX_MAX: usize = 16384;

fn poll_serial() {
    let f = fw();
    // A state update rebuilds the detail and cost screens; doing that under a finger
    // deletes the pressed object and the tap is lost. Leave the bytes in the RX buffer
    // until the finger is lifted. Only for the length of a tap, though: a long press or
    // a controller that keeps reporting a finger must never cut the link to the app.
    if f.touch_down && millis().wrapping_sub(f.touch_down_since) < 1500 {
        return;
    }
    let mut buf = [0u8; 256];
    loop {
        let n = unsafe { (host().serial_read)(buf.as_mut_ptr(), buf.len() as i32) };
        if n <= 0 {
            break;
        }
        for &c in &buf[..n as usize] {
            match c {
                b'\n' => {
                    let f = fw();
                    if !f.rx_overflow && !f.rx.is_empty() {
                        let line = core::mem::take(&mut f.rx);
                        if let Ok(s) = core::str::from_utf8(&line) {
                            handle_line(s);
                        }
                        let f = fw();
                        f.rx = line;
                    }
                    let f = fw();
                    f.rx.clear();
                    f.rx_overflow = false;
                }
                b'\r' => {}
                _ => {
                    let f = fw();
                    if f.rx.len() < RX_MAX - 1 {
                        f.rx.push(c);
                    } else {
                        f.rx_overflow = true;
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- mirror --
// Live bridge: while the app keeps asking (a lease of 10 s), every change on the screen
// goes to it as run-length encoded bands. A copy of the screen lives in PSRAM so a new
// viewer gets the whole picture at once.

const MIRROR_BAND_PX: i32 = 4096;

fn mark_dirty(x1: i32, y1: i32, x2: i32, y2: i32) {
    let d = &mut fw().dirty;
    if d.2 < 0 {
        *d = (x1, y1, x2, y2);
    } else {
        *d = (d.0.min(x1), d.1.min(y1), d.2.max(x2), d.3.max(y2));
    }
}

fn base64(input: &[u8], out: &mut Vec<u8>) {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for c in input.chunks(3) {
        let v = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        out.push(A[(v >> 18 & 63) as usize]);
        out.push(A[(v >> 12 & 63) as usize]);
        out.push(if c.len() > 1 {
            A[(v >> 6 & 63) as usize]
        } else {
            b'='
        });
        out.push(if c.len() > 2 {
            A[(v & 63) as usize]
        } else {
            b'='
        });
    }
}

/// Run-length encodes a band of the shadow screen: (count u8, rgb565 u16 little endian).
fn rle_band(rows: &[u16], w: usize, out: &mut Vec<u8>) {
    for row in rows.chunks(w) {
        let mut x = 0;
        while x < row.len() {
            let c = row[x];
            let mut run = 1;
            while x + run < row.len() && run < 255 && row[x + run] == c {
                run += 1;
            }
            out.extend_from_slice(&[run as u8, c as u8, (c >> 8) as u8]);
            x += run;
        }
    }
}

fn mirror_send() {
    let f = fw();
    if f.shadow.is_null()
        || !ahead(f.mirror_until)
        || f.dirty.2 < 0
        || millis().wrapping_sub(f.mirror_last) < 80
    {
        return;
    }
    f.mirror_last = millis();
    let (x1, y1, x2, y2) = f.dirty;
    let w = x2 - x1 + 1;
    f.dirty.2 = -1;
    let rows = (MIRROR_BAND_PX / w).max(1);
    // With a timeout of 0 the USB serial drops what does not fit; here every byte counts.
    unsafe { (host().serial_tx_timeout)(100) };
    let shadow = unsafe { core::slice::from_raw_parts(f.shadow, (f.w * f.h) as usize) };
    let (mut rle, mut b64) = (Vec::new(), Vec::new());
    let mut y = y1;
    while y <= y2 {
        let h = rows.min(y2 - y + 1);
        rle.clear();
        b64.clear();
        for yy in y..y + h {
            let start = (yy * f.w + x1) as usize;
            rle_band(&shadow[start..start + w as usize], w as usize, &mut rle);
        }
        base64(&rle, &mut b64);
        let head = alloc::format!(
            "{{\"t\":\"fb\",\"W\":{},\"H\":{},\"x\":{x1},\"y\":{y},\"w\":{w},\"h\":{h},\"d\":\"",
            f.w,
            f.h
        );
        if !write_all(head.as_bytes()) || !write_all(&b64) || !write_all(b"\"}\n") {
            fw().mirror_until = 0; // nobody reads; the app renews the lease when it wants more
            break;
        }
        y += rows;
    }
    unsafe { (host().serial_tx_timeout)(0) };
}

// ---------------------------------------------------------------- display --

unsafe extern "C" fn flush_cb(d: *mut lv_display_t, a: *const lv_area_t, px: *mut u8) {
    let a = unsafe { &*a };
    let (w, h) = (aw(a), ah(a));
    unsafe { (host().push)(a.x1, a.y1, w, h, px as *const u16) };
    let f = fw();
    if !f.shadow.is_null() {
        for r in 0..h {
            unsafe {
                core::ptr::copy_nonoverlapping(
                    (px as *const u16).add((r * w) as usize),
                    f.shadow.add(((a.y1 + r) * f.w + a.x1) as usize),
                    w as usize,
                );
            }
        }
        mark_dirty(a.x1, a.y1, a.x2, a.y2);
    }
    unsafe { lv_display_flush_ready(d) };
}

/// Touch debug mode: a red dot follows the finger, coordinates on screen and over serial.
fn touch_debug(touched: bool, x: i32, y: i32) {
    let f = fw();
    if !f.touch_debug {
        if !f.dbg_dot.is_null() {
            delete(f.dbg_dot);
            delete(f.dbg_label);
            f.dbg_dot = core::ptr::null_mut();
            f.dbg_label = core::ptr::null_mut();
        }
        f.dbg_was = false;
        return;
    }
    if f.dbg_dot.is_null() {
        let top = unsafe { lv_layer_top() };
        f.dbg_dot = box_(top);
        size(f.dbg_dot, 14, 14);
        radius(f.dbg_dot, 7);
        bg(f.dbg_dot, 0xFF0000, OPA_COVER);
        hide(f.dbg_dot, true);
        f.dbg_label = label(top, rb_ui::app::f12(), 0x000000, " touch debug ");
        bg(f.dbg_label, 0xFFFF00, OPA_COVER);
        align(f.dbg_label, LV_ALIGN_TOP_MID, 0, 0);
    }
    if touched {
        pos(f.dbg_dot, x - 7, y - 7);
        hide(f.dbg_dot, false);
        let (mut rx, mut ry) = (0, 0);
        let n = unsafe { (host().touch_raw)(&mut rx, &mut ry) };
        let (rx, ry) = if n > 0 { (rx, ry) } else { (-1, -1) };
        set_text(f.dbg_label, &alloc::format!(" x{x} y{y}  raw {rx},{ry} "));
        if !f.dbg_was {
            send(&proto::touch(x, y, rx, ry));
        }
    } else {
        hide(f.dbg_dot, true);
    }
    f.dbg_was = touched;
}

unsafe extern "C" fn touch_cb(_: *mut lv_indev_t, data: *mut lv_indev_data_t) {
    let data = unsafe { &mut *data };
    let (mut x, mut y) = (0, 0);
    let mut touched = unsafe { (host().touch)(&mut x, &mut y) };
    let f = fw();
    if !touched && ahead(f.vtap_until) {
        // a tap from the app's live view
        touched = true;
        (x, y) = f.vtap;
    }
    if touched && !f.touch_down {
        f.touch_down_since = millis();
    }
    f.touch_down = touched;
    touch_debug(touched, x, y);
    let f = fw();
    if touched && (f.current_bri == 0 || f.panel_asleep || f.swallow_touch) {
        // First tap on a dark screen only wakes it; it must not press a button.
        if !f.swallow_touch && !screen_should_be_on() {
            fw().peek_until_ms = millis().wrapping_add(peek_ms());
        }
        fw().swallow_touch = true;
        data.state = LV_INDEV_STATE_RELEASED;
        return;
    }
    if !touched {
        f.swallow_touch = false;
    }
    if api::on_touch(touched, x, y) {
        data.state = LV_INDEV_STATE_RELEASED;
        return;
    }
    if touched {
        data.point.x = x;
        data.point.y = y;
        data.state = LV_INDEV_STATE_PRESSED;
        if fw().peek_until_ms != 0 {
            fw().peek_until_ms = millis().wrapping_add(peek_ms());
        }
    } else {
        data.state = LV_INDEV_STATE_RELEASED;
    }
}

unsafe extern "C" fn tick_cb() -> u32 {
    millis()
}

// ------------------------------------------------------------------ hooks --

fn hook_millis() -> u32 {
    millis()
}
fn hook_fuel_sort(s: FuelSort) {
    pref_set(c"fsort", U8, s as u32);
}
fn hook_map(id: &str, w: i32, h: i32) {
    send(&proto::map_request(id, w, h));
}
fn hook_time(start: bool, customer: &str) {
    send(&proto::time_action(start, customer));
}

// -------------------------------------------------------------------- api --

/// Called once by main.cpp after the panel is initialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rb_setup(h: &'static Host) {
    *HOST.get() = Some(h);
    *HOOKS.get() = Hooks {
        millis: hook_millis,
        fuel_sort: hook_fuel_sort,
        map_request: hook_map,
        time_action: hook_time,
    };
    let f = fw();
    f.brightness = pref_get(c"bri", U8, 170) as i32;
    f.timeout_s = pref_get(c"timeout", U32, 120);
    f.rotation = (pref_get(c"rot", U8, 1) & 3) as i32;
    f.paired = pref_get(c"paired", BOOL, 0) != 0;
    let s = st();
    s.lang = if pref_get(c"lang", U8, 0) == 1 {
        Lang::De
    } else {
        Lang::En
    };
    s.show_left = pref_get(c"left", BOOL, 1) != 0;
    rb_ui::pal::set(pref_get(c"theme", U8, 0) as usize);
    s.fuel.sort = if pref_get(c"fsort", U8, 0) & 1 == 1 {
        FuelSort::Diesel
    } else {
        FuelSort::Petrol
    };
    f.rx.reserve(RX_MAX);

    unsafe {
        (h.set_rotation)(f.rotation);
        (h.brightness)(0);
        f.w = (h.width)();
        f.h = (h.height)();

        lv_init();
        lv_tick_set_cb(Some(tick_cb));
        let disp = lv_display_create(f.w, f.h);
        let buf_bytes = (f.w * 40 * 2) as usize;
        let buf1 = (h.alloc_dma)(buf_bytes);
        let buf2 = (h.alloc_dma)(buf_bytes);
        lv_display_set_buffers(
            disp,
            buf1,
            buf2,
            buf_bytes as u32,
            LV_DISPLAY_RENDER_MODE_PARTIAL,
        );
        lv_display_set_flush_cb(disp, Some(flush_cb));
        f.shadow = (h.alloc_psram)((f.w * f.h * 2) as usize) as *mut u16;
        if !f.shadow.is_null() {
            core::ptr::write_bytes(f.shadow, 0, (f.w * f.h) as usize);
        }
        let indev = lv_indev_create();
        lv_indev_set_type(indev, LV_INDEV_TYPE_POINTER);
        lv_indev_set_read_cb(indev, Some(touch_cb));
    }
    api::init(f.rotation & 1 == 1, f.paired);
    unsafe { lv_timer_handler() };
}

/// Called by main.cpp's loop(), about every 5 ms.
#[unsafe(no_mangle)]
pub extern "C" fn rb_loop() {
    poll_serial();
    mirror_send();
    let f = fw();
    if millis().wrapping_sub(f.last_tick) >= 1000 {
        f.last_tick = millis();
        api::on_tick();
    }
    update_power();
    let f = fw();
    if !f.panel_asleep {
        unsafe { lv_timer_handler() };
    } else if millis().wrapping_sub(f.slow_last) > 50 {
        // Keep LVGL's timers (and the touch poll that wakes the screen) running at a lower rate.
        f.slow_last = millis();
        unsafe { lv_timer_handler() };
    }
}
