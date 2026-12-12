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
