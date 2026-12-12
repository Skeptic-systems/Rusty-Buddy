#pragma once
#include <lvgl.h>

#include "state.h"

enum class LinkState : uint8_t {
  Waiting,    // never heard from the app since boot
  Connected,  // app is talking to us
  Lost,       // app stopped talking (PC asleep, app closed)
  PcSleeping, // app told us the PC is going to sleep / shutting down
};

// paired: this display has talked to the app before (skips the setup screen).
void ui_init(bool landscape, bool paired);
// Call after g_state changed (new state message).
void ui_on_state();
// Call after g_state.fuel changed (new fuel message).
void ui_on_fuel();
// Call after g_state.time changed (new time message).
void ui_on_time();
// The app's answer to a map request (see ui_on_map_request). Pixel positions are in
// the map area; `lines` is the app's line string. Copied, so it may be freed after.
struct MapAnswer {
  const char* id;
  const char* err;  // set when there is no map
  int16_t hx, hy, sx, sy;
  int32_t mpx;  // metres per 100 px
  const char* lines;
};
void ui_on_map(const MapAnswer& m);
// Call about once per second: clock, countdowns, "updated x min ago".
void ui_tick();
void ui_set_link(LinkState link);
// Feed every touch sample here before LVGL sees it. Returns true while a launcher swipe
// owns the finger; report "released" to LVGL then so no widget reacts to it.
bool ui_on_touch(bool pressed, int32_t x, int32_t y);
// Set by main: invoked when the user taps the refresh button.
extern void (*ui_on_refresh_request)();
// Set by main: the user picked which fuel the price list is sorted by (persist it).
extern void (*ui_on_fuel_sort)(FuelSort sort);
// Set by main: the user opened a station; ask the app for its map, w x h pixels.
extern void (*ui_on_map_request)(const char* id, int w, int h);
// Set by main: the big button of the Time app; start the timer for `customer` or stop it.
extern void (*ui_on_time_action)(bool start, const char* customer);
