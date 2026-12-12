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
};

extern AppState g_state;

inline int64_t now_unix() {
  return g_state.epoch_base + (int64_t)(millis() / 1000);
}
