//! Data the desktop app pushes over USB (see `proto.rs`).

use alloc::string::String;
use alloc::vec::Vec;

pub const MAX_PROVIDERS: usize = 4;
pub const MAX_WINDOWS: usize = 5;
pub const COST_DAYS: usize = 14;
pub const MAX_STATIONS: usize = 10;
/// Last 24 hours in half-hour steps, oldest first.
pub const FUEL_SLOTS: usize = 48;
pub const MAX_CUSTOMERS: usize = 12;

#[derive(Clone, Default)]
pub struct UsageWindow {
    pub label: String,
    /// Percent 0..100, -1 = unknown.
    pub used: i32,
    /// Unix seconds, 0 = unknown.
    pub reset: i64,
}

#[derive(Clone, Default)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub plan: String,
    pub account: String,
    pub error: String,
    /// 0xRRGGBB accent.
    pub color: u32,
    pub ok: bool,
    /// Unix seconds of the last successful read.
    pub updated: i64,
    /// Estimated API value of the last 30 days in cents, -1 = unknown.
    pub cost30: i32,
    pub windows: Vec<UsageWindow>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Lang {
    #[default]
    En,
    De,
}

#[derive(Clone, Default)]
pub struct CostSeries {
    pub name: String,
    pub color: u32,
    /// Oldest first, last = today (cents).
    pub days: [i32; COST_DAYS],
    /// Last 30 days.
    pub month: i32,
}

/// Estimated API cost, computed by the app from the local session logs (cents).
#[derive(Clone, Default)]
pub struct CostData {
    pub valid: bool,
    pub today: i32,
    pub week: i32,
    pub month: i32,
    /// First day, middle day, "Today".
    pub x_labels: [String; 3],
    pub series: Vec<CostSeries>,
}

/// Prices are tenths of a cent (1789 = 1,78 9), 0 = not sold / unknown.
#[derive(Clone, Default)]
pub struct Station {
    /// The app's station id, for the map.
    pub id: String,
    pub name: String,
    pub street: String,
    /// Tenths of a km.
    pub dist: i32,
    pub open: bool,
    pub diesel: i32,
    pub petrol: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum FuelSort {
    #[default]
    Petrol,
    Diesel,
}

/// Fuel prices around the user's place (Germany, MTS-K via TankPuls).
#[derive(Clone)]
pub struct FuelData {
    /// The app sent fuel data at least once.
    pub received: bool,
    /// The user picked a place in the app.
    pub set: bool,
    /// Short problem text ("API key refused"), empty = fine.
    pub err: String,
    pub place: String,
    /// Which petrol price `petrol` holds.
    pub petrol: String,
    pub radius: i32,
    pub updated: i64,
    pub st: Vec<Station>,
    pub hist_diesel: [i32; FUEL_SLOTS],
    pub hist_petrol: [i32; FUEL_SLOTS],
    /// List order, chosen on the display.
    pub sort: FuelSort,
}

impl Default for FuelData {
    fn default() -> Self {
        Self {
            received: false,
            set: false,
            err: String::new(),
            place: String::new(),
            petrol: "E5".into(),
            radius: 5,
            updated: 0,
            st: Vec::new(),
            hist_diesel: [0; FUEL_SLOTS],
            hist_petrol: [0; FUEL_SLOTS],
            sort: FuelSort::Petrol,
        }
    }
}

/// Time tracking (`time` message). Seconds are finished times only; the display adds
/// the running timer itself, so its clock keeps counting between messages.
#[derive(Clone, Default)]
pub struct Customer {
    pub id: String,
    pub name: String,
    /// Index into time_icons.inc.
    pub icon: u8,
    /// Not billed yet, seconds.
    pub open: i32,
    /// Recorded today (billed or not), seconds.
    pub today: i32,
    /// Last bill, unix seconds (0 = none).
    pub bill_at: i64,
    /// What that bill counted.
    pub bill_secs: i32,
}

#[derive(Clone, Default)]
pub struct TimeData {
    pub received: bool,
    pub c: Vec<Customer>,
    /// Customer whose timer runs, empty = none.
    pub run_id: String,
    pub run_start: i64,
    /// The customer used last (shown when nothing runs).
    pub last: String,
}

#[derive(Clone)]
pub struct AppState {
    pub providers: Vec<Provider>,
    pub have_data: bool,
    /// Bumps on every state message.
    pub data_rev: u32,
    /// Bumps when the provider set changes.
    pub layout_rev: u32,
    /// Clock: unix time = epoch_base + millis()/1000.
    pub epoch_base: i64,
    /// Seconds east of UTC.
    pub tz_offset: i32,
    pub clock_valid: bool,
    pub lang: Lang,
    /// Gauges show what is left (true) or what is used.
    pub show_left: bool,
    pub cost: CostData,
    pub fuel: FuelData,
    pub time: TimeData,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            providers: Vec::new(),
            have_data: false,
            data_rev: 0,
            layout_rev: 0,
            epoch_base: 0,
            tz_offset: 0,
            clock_valid: false,
            lang: Lang::En,
            show_left: true,
            cost: CostData::default(),
            fuel: FuelData::default(),
            time: TimeData::default(),
        }
    }
}
