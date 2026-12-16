//! Headless renderer for the Rusty Buddy UI: draws screens into memory and writes PPM
//! screenshots. Used to check layouts without the hardware. Same scenario as the C++
//! simulator had (sim.cpp, removed), so old and new shots can be compared side by side.
//!   rb-sim <out_prefix> <landscape:0|1> <lang:en|de> [theme]

use std::fs;
use std::io::Write;

use rb_ui::api::{self, MapAnswer};
use rb_ui::app::{HOOKS, Hooks, LinkState, st};
use rb_ui::lv::*;
use rb_ui::state::*;

static MS: G<u32> = G::new(0);
static FB: G<Vec<u16>> = G::new(Vec::new());
static WH: G<(i32, i32)> = G::new((0, 0));
static TOUCH: G<(i32, i32)> = G::new((-1, -1));
static MAP_REQ: G<(String, i32, i32)> = G::new((String::new(), 0, 0));

fn millis() -> u32 {
    *MS.get()
}

unsafe extern "C" fn tick_cb() -> u32 {
    millis()
}

unsafe extern "C" fn flush_cb(d: *mut lv_display_t, a: *const lv_area_t, px: *mut u8) {
    let (w, _) = *WH.get();
    let fb = FB.get();
    let a = unsafe { &*a };
    let mut p = px as *const u16;
    for y in a.y1..=a.y2 {
        for x in a.x1..=a.x2 {
            unsafe {
                fb[(y * w + x) as usize] = *p;
                p = p.add(1);
            }
        }
    }
    unsafe { lv_display_flush_ready(d) };
}

unsafe extern "C" fn touch_cb(_: *mut lv_indev_t, data: *mut lv_indev_data_t) {
    let (x, y) = *TOUCH.get();
    let data = unsafe { &mut *data };
    if api::on_touch(x >= 0, x, y) {
        data.state = LV_INDEV_STATE_RELEASED;
        return;
    }
    if x >= 0 {
        data.point.x = x;
        data.point.y = y;
        data.state = LV_INDEV_STATE_PRESSED;
    } else {
        data.state = LV_INDEV_STATE_RELEASED;
    }
}

fn run(ms: u32) {
    let mut t = 0;
    while t < ms {
        *MS.get() += 5;
        unsafe { lv_timer_handler() };
        t += 5;
    }
}

fn shot(path: &str) {
    run(400);
    unsafe { lv_refr_now(core::ptr::null_mut()) };
    let (w, h) = *WH.get();
    let mut out = format!("P6 {w} {h} 255\n").into_bytes();
    for &c in FB.get().iter() {
        out.extend_from_slice(&[
            (((c >> 11) & 0x1f) << 3) as u8,
            (((c >> 5) & 0x3f) << 2) as u8,
            ((c & 0x1f) << 3) as u8,
        ]);
    }
    fs::File::create(path)
        .and_then(|mut f| f.write_all(&out))
        .expect("write shot");
}

fn tap(x: i32, y: i32) {
    *TOUCH.get() = (x, y);
    run(120);
    *TOUCH.get() = (-1, -1);
    run(400);
}

/// Finger down at (x, y0), drag to y1, lift.
fn swipe(x: i32, y0: i32, y1: i32) {
    for i in 0..=10 {
        *TOUCH.get() = (x, y0 + (y1 - y0) * i / 10);
        run(20);
    }
    *TOUCH.get() = (-1, -1);
    run(600);
}

/// The display asks the app for a station map; the sim answers from
/// sim/maps/map-<w>x<h>.txt (first line "hx hy sx sy mpx", second the line string).
fn map_request(id: &str, w: i32, h: i32) {
    *MAP_REQ.get() = (id.into(), w, h);
    println!("map request {id} {w}x{h}");
}

fn map_answer() {
    let (id, w, h) = MAP_REQ.get().clone();
    let path = format!("{}/maps/map-{w}x{h}.txt", env!("CARGO_MANIFEST_DIR"));
    let Ok(text) = fs::read_to_string(&path) else {
        println!("no {path}");
        return;
    };
    let mut lines = text.lines();
    let head: Vec<i32> = lines
        .next()
        .unwrap_or("")
        .split_whitespace()
        .filter_map(|v| v.parse().ok())
        .collect();
    let body = lines.next().unwrap_or("").trim();
    if head.len() == 5 {
        api::on_map(&MapAnswer {
            id: &id,
            err: "",
            hx: head[0],
            hy: head[1],
            sx: head[2],
            sy: head[3],
            mpx: head[4],
            lines: body,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn provider(
    id: &str,
    name: &str,
    plan: &str,
    color: u32,
    u0: i32,
    u1: i32,
    now: i64,
    ok: bool,
    err: &str,
) -> Provider {
    let de = st().lang == Lang::De;
    let w = |label: &str, used: i32, reset: i64| UsageWindow {
        label: label.into(),
        used,
        reset,
    };
    Provider {
        id: id.into(),
        name: name.into(),
        plan: plan.into(),
        account: "Jonas".into(),
        error: err.into(),
        color,
        ok,
        updated: now - 90,
        cost30: 22690,
        windows: vec![
            w(
                if de { "5 Std" } else { "5h" },
                u0,
                now + 2 * 3600 + 13 * 60,
            ),
            w(
                if de { "Woche" } else { "Week" },
                u1,
                now + 3 * 86400 + 4 * 3600,
            ),
            w(
                if de { "Opus Woche" } else { "Opus Week" },
                9,
                now + 3 * 86400 + 4 * 3600,
            ),
        ],
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "shot".into());
    let landscape = args.get(2).is_none_or(|a| a != "0");
    st().lang = if args.get(3).is_some_and(|a| a == "de") {
        Lang::De
    } else {
        Lang::En
    };
    if let Some(theme) = args.get(4) {
        rb_ui::pal::set(rb_ui::pal::index_of(theme).expect("unknown theme"));
    }
    let de = st().lang == Lang::De;
    let (w, h) = if landscape { (320, 240) } else { (240, 320) };
    *WH.get() = (w, h);
    *FB.get() = vec![0; (w * h) as usize];
    let p = |name: &str| format!("{out}-{name}.ppm");

    *HOOKS.get() = Hooks {
        millis,
        fuel_sort: |_| {},
        map_request: |_, _, _| {},
        time_action: |_, _| {},
    };

    unsafe {
        lv_init();
        lv_tick_set_cb(Some(tick_cb));
        let disp = lv_display_create(w, h);
        static mut BUF: [u16; 320 * 40] = [0; 320 * 40];
        lv_display_set_buffers(
            disp,
            (&raw mut BUF).cast(),
            core::ptr::null_mut(),
            (320 * 40 * 2) as u32,
            LV_DISPLAY_RENDER_MODE_PARTIAL,
        );
        lv_display_set_flush_cb(disp, Some(flush_cb));
        let indev = lv_indev_create();
        lv_indev_set_type(indev, LV_INDEV_TYPE_POINTER);
        lv_indev_set_read_cb(indev, Some(touch_cb));
    }

    api::init(landscape, false);
    run(600);
    shot(&p("0a-search"));
    run(6500); // unpaired: the setup screen slides in
    shot(&p("0b-setup"));
    api::set_link(LinkState::Connected); // app answers
    run(300);
    shot(&p("0c-found"));
    run(2500);

    let now: i64 = 1796940000;
    {
        let s = st();
        s.epoch_base = now;
        s.tz_offset = 3600;
        s.clock_valid = true;
        s.providers = vec![
            provider("claude", "Claude", "Pro", 0xD97757, 47, 16, now, true, ""),
            provider("codex", "Codex", "Plus", 0x20A8B0, 82, 93, now, true, ""),
        ];
        s.have_data = true;
        s.layout_rev = 1;
    }
    api::set_link(LinkState::Connected);
    api::on_state();
    {
        let c = &mut st().cost;
        c.valid = true;
        c.today = 423;
        c.week = 6027;
        c.month = 22812;
        c.x_labels = if de {
            ["28.11.".into(), "05.12.".into(), "Heute".into()]
        } else {
            ["Nov 28".into(), "Dec 5".into(), "Today".into()]
        };
        c.series = vec![
            CostSeries {
                name: "Claude".into(),
                color: 0xD97757,
                month: 22690,
                days: [
                    640, 1210, 0, 380, 2210, 1730, 950, 0, 120, 1400, 2650, 880, 1310, 423,
                ],
            },
            CostSeries {
                name: "Codex".into(),
                color: 0x20A8B0,
                month: 122,
                days: [0, 20, 0, 0, 35, 0, 0, 0, 0, 12, 40, 0, 15, 0],
            },
        ];
    }
    api::on_state();
    shot(&p("1-home"));
    st().show_left = false; // gauges show what is used
    api::on_state();
    shot(&p("1b-home-used"));
    st().show_left = true;
    api::on_state();

    swipe(w / 2, h - 6, h - 120); // up from the bottom edge: app launcher
    shot(&p("6-launcher"));
    swipe(w / 2, 80, 200); // down: back to the tracker
    shot(&p("7-back"));

    // fuel app: before the app sent a place, then with prices
    swipe(w / 2, h - 6, h - 120);
    tap(
        if landscape { 160 } else { 176 },
        if landscape { 112 } else { 107 },
    ); // "Fuel" tile
    shot(&p("8a-fuel-empty"));
    {
        let f = &mut st().fuel;
        f.received = true;
        f.set = true;
        f.place = "Langwieder Hauptstr. 10".into();
        f.petrol = "E5".into();
        f.radius = 5;
        f.updated = now - 120;
        let list = [
            ("ARAL", "Bodenseestr. 252", 8, true, 1689, 1799),
            ("Shell", "Verdistr. 141", 14, true, 1659, 1779),
            ("JET", "Landsberger Str. 448", 21, true, 1639, 1749),
            ("Total", "Am Knie 6", 27, true, 1669, 1769),
            ("star", "Pasinger Str. 3", 33, false, 1649, 1759),
            ("Esso", "Fürstenrieder Str. 270", 39, true, 1699, 1819),
            (
                "Tankstelle Müller Söhne",
                "Lochhausener Str. 21",
                44,
                true,
                1679,
                0,
            ),
        ];
        f.st = list
            .iter()
            .enumerate()
            .map(|(i, &(n, a, d, o, di, b))| Station {
                id: format!("st-{i}"),
                name: n.into(),
                street: a.into(),
                dist: d,
                open: o,
                diesel: di,
                petrol: b,
            })
            .collect();
        // a typical day: dear in the morning, cheaper in the evening, gaps at first
        for i in 0..FUEL_SLOTS {
            let hour = (14 + i / 2) % 24; // slot 0 = 24 h ago
            let hour = hour as i32;
            let base = if !(1..20).contains(&hour) {
                0
            } else if hour < 6 {
                60
            } else if hour < 12 {
                90 - (hour - 6) * 8
            } else {
                40 - (hour - 12) * 3
            };
            f.hist_petrol[i] = if i < 6 {
                0
            } else {
                1749 + base + (i as i32 % 3) * 4
            };
            f.hist_diesel[i] = if i < 6 {
                0
            } else {
                1639 + base - 10 + (i as i32 % 4) * 3
            };
        }
        f.sort = FuelSort::Petrol;
    }
    api::on_fuel();
    shot(&p("8b-fuel"));
    tap(w * 3 / 4, 72); // Diesel tile: sort by diesel
    shot(&p("8c-fuel-diesel"));
    // a station's sketch map: waiting, half drawn, done
    HOOKS.get().map_request = map_request;
    tap(60, if landscape { 120 } else { 128 }); // first row
    shot(&p("8f-map-wait"));
    map_answer();
    run(300);
    unsafe { lv_refr_now(core::ptr::null_mut()) };
    shot(&p("8g-map-drawing"));
    run(2000);
    shot(&p("8h-map"));
    tap(20, 20); // back
    run(400);
    tap(w - 73, h - 16); // trend button (left of the apps button)
    shot(&p("8d-trend"));
    tap(20, 20); // back
    swipe(w / 2, h - 6, h - 120);
    shot(&p("8e-launcher-fuel"));
    tap(
        if landscape { 58 } else { 63 },
        if landscape { 112 } else { 107 },
    ); // "Usage" tile
    run(400);

    // time tracking: empty, customers, running, the customer list, switching, stopping
    swipe(w / 2, h - 6, h - 120);
    tap(
        if landscape { 262 } else { 63 },
        if landscape { 112 } else { 219 },
    ); // "Time" tile
    shot(&p("9a-time-empty"));
    {
        let t = &mut st().time;
        t.received = true;
        let cs = [
            ("Acme GmbH", 1, 14 * 3600 + 30 * 60, 2 * 3600 + 10 * 60),
            ("Bäckerei Huber", 7, 3 * 3600 + 5 * 60, 0),
            ("Studio Nord", 8, 45 * 60, 45 * 60),
            ("Waldkita Sonnenschein e.V.", 6, 0, 0),
            ("Code & Co", 4, 6 * 3600, 0),
            ("Privat", 3, 20 * 60, 20 * 60),
            ("Musikschule", 14, 0, 0),
        ];
        t.c = cs
            .iter()
            .enumerate()
            .map(|(i, &(n, icon, open, today))| Customer {
                id: format!("c{i}"),
                name: n.into(),
                icon,
                open,
                today,
                bill_at: 0,
                bill_secs: 0,
            })
            .collect();
        t.c[0].bill_at = now - 9 * 86400;
        t.c[0].bill_secs = 22 * 3600 + 15 * 60;
        t.last = "c0".into();
    }
    api::on_time();
    shot(&p("9b-time"));
    HOOKS.get().time_action =
        |start, c| println!("time {} {c}", if start { "start" } else { "stop" });
    let (bx, by) = if landscape { (239, 126) } else { (120, 210) };
    tap(bx, by); // start
    for _ in 0..83 {
        run(1000);
        api::on_tick();
    }
    shot(&p("9c-time-running"));
    tap(
        if landscape { 80 } else { 60 },
        if landscape { 120 } else { 88 },
    ); // the customer card: list
    shot(&p("9d-customers"));
    tap(if landscape { 159 } else { 177 }, 89); // second customer
    shot(&p("9e-time-other"));
    tap(bx, by); // start for this one: the first one stops
    for _ in 0..12 {
        run(1000);
        api::on_tick();
    }
    tap(bx, by); // stop
    run(300);
    shot(&p("9f-time-stopped"));
    tap(bx, by); // start again
    run(1000);
    api::on_tick();
    swipe(w / 2, h - 6, h - 120);
    shot(&p("9g-launcher-time"));
    tap(
        if landscape { 58 } else { 63 },
        if landscape { 112 } else { 107 },
    ); // back to Usage
    run(400);

    // above the cost chip (bottom right): its invisible touch margin still catches it
    tap(w - 64, h - 50);
    shot(&p("5-costs"));
    tap(20, 20); // back
    run(400);

    // open Claude's detail page
    tap(
        if landscape { 70 } else { 120 },
        if landscape { 120 } else { 100 },
    );
    shot(&p("2-detail"));
    tap(20, 20); // back

    // error state + single provider
    st().providers = vec![provider(
        "claude",
        "Claude",
        "Max 20x",
        0xD97757,
        12,
        4,
        now,
        false,
        if de {
            "Login abgelaufen"
        } else {
            "Login expired"
        },
    )];
    st().layout_rev = 2;
    api::on_state();
    shot(&p("3-single-error"));

    api::set_link(LinkState::PcSleeping);
    shot(&p("4-sleeping"));
}
