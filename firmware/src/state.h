#pragma once
#include <Arduino.h>

// Data the desktop app pushes over USB. Text is Latin-1 (the fonts carry umlauts
// since 0.1.5); the app transliterates anything beyond that.

constexpr int MAX_PROVIDERS = 4;
constexpr int MAX_WINDOWS = 5;

struct UsageWindow {
  char label[24];
  int used;         // percent 0..100, -1 = unknown
  int64_t reset;    // unix seconds, 0 = unknown
};

struct Provider {
  char id[16];
  char name[24];
  char plan[24];
  char account[40];
  char error[96];
  uint32_t color;   // 0xRRGGBB accent
  bool ok;
  int64_t updated;  // unix seconds of the last successful read
  int32_t cost30;   // estimated API value of the last 30 days in cents, -1 = unknown
  int window_count;
  UsageWindow windows[MAX_WINDOWS];
};

enum class Lang : uint8_t { En = 0, De = 1 };

// Estimated API cost, computed by the app from the local session logs (cents).
constexpr int COST_DAYS = 14;

struct CostSeries {
  char name[24];
  uint32_t color;
  int32_t days[COST_DAYS];  // oldest first, last = today
  int32_t month;            // last 30 days
};

struct CostData {
  bool valid = false;
  int32_t today = 0, week = 0, month = 0;
  char x_labels[3][16] = {};  // first day, middle day, "Today"
  int series_count = 0;
  CostSeries series[MAX_PROVIDERS];
};

// Fuel prices around the user's place, pushed by the app (Germany, MTS-K via TankPuls).
// Prices are tenths of a cent (1789 = 1,78 9), 0 = not sold / unknown.
constexpr int MAX_STATIONS = 10;
constexpr int FUEL_SLOTS = 48;  // last 24 hours in half-hour steps, oldest first

struct Station {
  char id[40];  // the app's station id, for the map
  char name[20];
  char street[28];
  int16_t dist;     // tenths of a km
  bool open;
  int16_t diesel;
  int16_t petrol;
};

enum class FuelSort : uint8_t { Petrol = 0, Diesel = 1 };

struct FuelData {
  bool received = false;  // the app sent fuel data at least once
  bool set = false;       // the user picked a place in the app
  char err[32] = {};      // short problem text ("API key refused"), empty = fine
  char place[40] = {};
  char petrol[4] = "E5";  // which petrol price `petrol` holds
  int radius = 5;
  int64_t updated = 0;
  int count = 0;
  Station st[MAX_STATIONS];
  int16_t hist_diesel[FUEL_SLOTS] = {};
  int16_t hist_petrol[FUEL_SLOTS] = {};
  FuelSort sort = FuelSort::Petrol;  // list order, chosen on the display
};

// Time tracking, pushed by the app (`time` message). Seconds are finished times only;
// the display adds the running timer itself, so its clock keeps counting between messages.
constexpr int MAX_CUSTOMERS = 12;

struct Customer {
  char id[16];
  char name[24];
  uint8_t icon;       // index into time_icons.inc
  int32_t open;       // not billed yet, seconds
  int32_t today;      // recorded today (billed or not), seconds
  int64_t bill_at;    // last bill, unix seconds (0 = none)
  int32_t bill_secs;  // what that bill counted
};

struct TimeData {
  bool received = false;  // the app sent time data at least once
  int count = 0;
  Customer c[MAX_CUSTOMERS];
  char run_id[16] = {};   // customer whose timer runs, empty = none
  int64_t run_start = 0;
  char last[16] = {};     // the customer used last (shown when nothing runs)
};

struct AppState {
  int provider_count = 0;
  Provider providers[MAX_PROVIDERS];
  bool have_data = false;
  uint32_t data_rev = 0;      // bumps on every state message
  uint32_t layout_rev = 0;    // bumps when the provider set changes
  // Clock: unix time = epoch_base + millis()/1000
  int64_t epoch_base = 0;
  int32_t tz_offset = 0;      // seconds east of UTC
  bool clock_valid = false;
  Lang lang = Lang::En;
  bool show_left = true;      // gauges show what is left (true) or what is used
  CostData cost;
  FuelData fuel;
  TimeData time;
};

extern AppState g_state;

inline int64_t now_unix() {
  return g_state.epoch_base + (int64_t)(millis() / 1000);
}
