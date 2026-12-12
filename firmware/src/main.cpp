// Rusty Buddy firmware: shows AI usage limits pushed by the desktop app over USB.
//
// Protocol: newline-delimited JSON over the native USB serial port (any baud).
//   host -> device
//     {"t":"hello"}                                  -> device answers with its hello
//     {"t":"state","now":..,"tz":..,"providers":[..],"cost":{..}} usage snapshot (also a heartbeat)
//     {"t":"ping","now":..,"tz":..}                  heartbeat
//     {"t":"fuel","set":true,"err":"","place":..,"pet":"E5","r":5,"upd":..,
//      "s":[{"n":"ARAL","a":"Hauptstr. 3","d":12,"o":true,"di":1659,"b":1789}],
//      "h":{"di":[48 x price],"b":[48 x price]}}     fuel prices (tenths of a cent, d in 100 m)
//     {"t":"power","on":false}                       PC goes to sleep / shuts down
//     {"t":"cfg","bri":0-255,"timeout":s,"rot":0-3,"lang":"de","left":true,"dbg":true}
//                                                    left: gauges show what is left (else what is used)
//                                                    dbg: touch debug overlay (not persisted)
//   device -> host
//     {"t":"hello","fw":"rusty-buddy","ver":"x.y.z","proto":1,...}
//     {"t":"refresh"}                                user tapped the refresh button
//     {"t":"touch","x":..,"y":..,"rx":..,"ry":..}    finger down (only in touch debug mode)
//
// Power: the screen stays on while a PC is on the other end of the USB cable. It goes
// dark when the app says so (PC shuts down or sleeps, or an option the user turned on)
// or when the USB host stops talking (PC off or asleep, USB port still powered).
// An app that is merely silent (closed, crashed, updating) only changes the status line.
// A tap on the dark screen shows it for a few seconds.

#include <Arduino.h>
#include <ArduinoJson.h>
#include <Preferences.h>
#include <lvgl.h>

#include "board.h"
#include "state.h"
#include "ui.h"
#include "version.h"

AppState g_state;

static LGFX tft;
static Preferences prefs;

// ------------------------------------------------------------- settings ---
static uint8_t cfg_brightness = 170;
static uint32_t cfg_timeout_s = 120;
static uint8_t cfg_rotation = 1;  // 1 = landscape, USB on the left
static bool cfg_touch_debug = false;  // red dot + coordinates; set by the app, not persisted

// ----------------------------------------------------------------- power ---
static bool host_ever_seen = false;
static bool host_says_off = false;
static uint32_t last_host_ms = 0;
static uint32_t peek_until_ms = 0;
static int current_bri = 0;
static bool panel_asleep = false;
static LinkState link_state = LinkState::Waiting;
static bool swallow_touch = false;
static bool paired = false;  // has talked to the app at least once (persisted)

constexpr uint32_t BOOT_GRACE_MS = 5UL * 60UL * 1000UL;  // show the welcome screen this long
constexpr uint32_t PEEK_MS = 20UL * 1000UL;
// Without the app the screen shows setup help; give people time to scan the QR code.
constexpr uint32_t PEEK_SETUP_MS = 90UL * 1000UL;

static uint32_t peek_ms() { return host_ever_seen ? PEEK_MS : PEEK_SETUP_MS; }

static bool host_alive() {
  return host_ever_seen && (millis() - last_host_ms) < cfg_timeout_s * 1000UL;
}

// The USB host sends a start-of-frame every millisecond while the PC is running; a PC
// that is off or asleep stops (even when the port keeps supplying power).
constexpr uint32_t USB_GONE_MS = 3000;
static bool usb_present = false;
static uint32_t usb_seen_ms = 0;

static void update_usb() {
  bool plugged = Serial.isPlugged();
  if (plugged) {
    if (!usb_present && host_says_off) {
      // The PC is back (after a shutdown or sleep): light up until the app says otherwise.
      host_says_off = false;
    }
    usb_present = true;
    usb_seen_ms = millis();
  } else if (usb_present && millis() - usb_seen_ms > USB_GONE_MS) {
    usb_present = false;
  }
}

static bool screen_should_be_on() {
  if (peek_until_ms && (int32_t)(peek_until_ms - millis()) > 0) return true;
  if (!usb_present) return !host_ever_seen && millis() < BOOT_GRACE_MS;  // power bank, charger, PC off
  return !host_says_off;
}

static void set_link(LinkState s) {
  if (s == link_state) return;
  link_state = s;
  ui_set_link(s);
}

static void update_power() {
  update_usb();
  if (host_ever_seen) {
    if (host_says_off) {
      set_link(LinkState::PcSleeping);
    } else if (host_alive()) {
      set_link(LinkState::Connected);
    } else {
      set_link(LinkState::Lost);
    }
  }

  int target = screen_should_be_on() ? cfg_brightness : 0;
  if (target > 0 && panel_asleep) {
    tft.wakeup();
    delay(120);  // ILI9341 needs 120 ms after SLPOUT before it takes pixels
    panel_asleep = false;
    lv_obj_invalidate(lv_screen_active());
  }
  if (current_bri != target) {
    // Gentle fade, ~0.5 s for a full sweep at a 5 ms loop.
    int step = max(1, abs(target - current_bri) / 12);
    current_bri += target > current_bri ? step : -step;
    if (abs(target - current_bri) < step) current_bri = target;
    tft.setBrightness(current_bri);
  }
  if (target == 0 && current_bri == 0 && !panel_asleep) {
    tft.sleep();
    panel_asleep = true;
  }
}

static void heard_from_host() {
  host_ever_seen = true;
  last_host_ms = millis();
}

// ---------------------------------------------------------------- serial ---
static void send_json(JsonDocument& doc) {
  if (!Serial) return;
  serializeJson(doc, Serial);
  Serial.print('\n');
}

static void send_hello() {
  JsonDocument doc;
  doc["t"] = "hello";
  doc["fw"] = "rusty-buddy";
  doc["ver"] = FW_VERSION;
  doc["proto"] = FW_PROTOCOL;
  doc["board"] = "freenove-fnk0104b";
  doc["w"] = tft.width();
  doc["h"] = tft.height();
  doc["rot"] = cfg_rotation;
  doc["bri"] = cfg_brightness;
  doc["timeout"] = cfg_timeout_s;
  doc["lang"] = g_state.lang == Lang::De ? "de" : "en";
  doc["left"] = g_state.show_left;
  doc["dbg"] = cfg_touch_debug;
  send_json(doc);
}

static void request_refresh() {
  JsonDocument doc;
  doc["t"] = "refresh";
  send_json(doc);
}

static void copy_str(char* dst, size_t n, const char* src) {
  strncpy(dst, src ? src : "", n - 1);
  dst[n - 1] = 0;
}

static void apply_clock(JsonDocument& doc) {
  if (doc["now"].is<int64_t>()) {
    int64_t now = doc["now"].as<int64_t>();
    if (now > 1600000000) {
      g_state.epoch_base = now - (int64_t)(millis() / 1000);
      g_state.clock_valid = true;
    }
  }
  if (doc["tz"].is<int32_t>()) g_state.tz_offset = doc["tz"].as<int32_t>();
}

static void apply_state(JsonDocument& doc) {
  apply_clock(doc);
  JsonArray arr = doc["providers"].as<JsonArray>();
  int n = 0;
  bool same_layout = true;
  for (JsonObject jp : arr) {
    if (n >= MAX_PROVIDERS) break;
    Provider& p = g_state.providers[n];
    const char* id = jp["id"] | "";
    if (n >= g_state.provider_count || strcmp(p.id, id) != 0) same_layout = false;
    copy_str(p.id, sizeof p.id, id);
    copy_str(p.name, sizeof p.name, jp["name"] | id);
    copy_str(p.plan, sizeof p.plan, jp["plan"] | "");
    copy_str(p.account, sizeof p.account, jp["account"] | "");
    copy_str(p.error, sizeof p.error, jp["err"] | "");
    p.color = strtoul(jp["color"] | "B0A090", nullptr, 16);
    p.ok = jp["ok"] | true;
    p.updated = jp["upd"] | (int64_t)0;
    p.cost30 = jp["c30"].isNull() ? -1 : jp["c30"].as<int32_t>();
    int w = 0;
    for (JsonObject jw : jp["win"].as<JsonArray>()) {
      if (w >= MAX_WINDOWS) break;
      UsageWindow& uw = p.windows[w];
      copy_str(uw.label, sizeof uw.label, jw["l"] | "");
      uw.used = jw["u"].isNull() ? -1 : constrain(jw["u"].as<int>(), 0, 100);
      uw.reset = jw["r"] | (int64_t)0;
      w++;
    }
    p.window_count = w;
    n++;
  }
  if (n != g_state.provider_count) same_layout = false;

  CostData& c = g_state.cost;
  JsonObject jc = doc["cost"].as<JsonObject>();
  c.valid = !jc.isNull();
  if (c.valid) {
    c.today = jc["t"] | 0;
    c.week = jc["w"] | 0;
    c.month = jc["m"] | 0;
    for (int i = 0; i < 3; i++) copy_str(c.x_labels[i], sizeof c.x_labels[i], jc["x"][i] | "");
    int s = 0;
    for (JsonObject js : jc["s"].as<JsonArray>()) {
      if (s >= MAX_PROVIDERS) break;
      CostSeries& cs = c.series[s];
      copy_str(cs.name, sizeof cs.name, js["n"] | "");
      cs.color = strtoul(js["c"] | "B0A090", nullptr, 16);
      cs.month = js["m"] | 0;
      JsonArray v = js["v"].as<JsonArray>();
      int count = v.size();
      // Right-align: the last value is always today.
      for (int d = 0; d < COST_DAYS; d++) {
        int src = count - COST_DAYS + d;
        cs.days[d] = src >= 0 ? v[src].as<int32_t>() : 0;
      }
      s++;
    }
    c.series_count = s;
  }
  g_state.provider_count = n;
  g_state.have_data = true;
  g_state.data_rev++;
  if (!same_layout) g_state.layout_rev++;
  ui_on_state();
}

static void apply_fuel(JsonDocument& doc) {
  FuelData& f = g_state.fuel;
  f.received = true;
  f.set = doc["set"] | false;
  copy_str(f.err, sizeof f.err, doc["err"] | "");
  copy_str(f.place, sizeof f.place, doc["place"] | "");
  copy_str(f.petrol, sizeof f.petrol, doc["pet"] | "E5");
  f.radius = doc["r"] | 5;
  f.updated = doc["upd"] | (int64_t)0;
  int n = 0;
  for (JsonObject js : doc["s"].as<JsonArray>()) {
    if (n >= MAX_STATIONS) break;
    Station& s = f.st[n++];
    copy_str(s.name, sizeof s.name, js["n"] | "");
    copy_str(s.street, sizeof s.street, js["a"] | "");
    s.dist = js["d"] | 0;
    s.open = js["o"] | true;
    s.diesel = js["di"] | 0;
    s.petrol = js["b"] | 0;
  }
  f.count = n;
  JsonArray hd = doc["h"]["di"].as<JsonArray>();
  JsonArray hb = doc["h"]["b"].as<JsonArray>();
  for (int i = 0; i < FUEL_SLOTS; i++) {
    // Right-aligned like the cost days: the last value is always "now".
    int src_d = (int)hd.size() - FUEL_SLOTS + i;
    int src_b = (int)hb.size() - FUEL_SLOTS + i;
    f.hist_diesel[i] = src_d >= 0 ? hd[src_d].as<int16_t>() : 0;
    f.hist_petrol[i] = src_b >= 0 ? hb[src_b].as<int16_t>() : 0;
  }
  ui_on_fuel();
}

static void save_fuel_sort(FuelSort s) { prefs.putUChar("fsort", (uint8_t)s); }

static void apply_cfg(JsonDocument& doc) {
  bool restart = false;
  if (doc["bri"].is<int>()) {
    cfg_brightness = constrain(doc["bri"].as<int>(), 8, 255);
    prefs.putUChar("bri", cfg_brightness);
  }
  if (doc["timeout"].is<int>()) {
    cfg_timeout_s = constrain(doc["timeout"].as<int>(), 15, 3600);
    prefs.putUInt("timeout", cfg_timeout_s);
  }
  if (doc["rot"].is<int>()) {
    uint8_t r = doc["rot"].as<int>() & 3;
    if (r != cfg_rotation) {
      prefs.putUChar("rot", r);
      restart = true;
    }
  }
  if (doc["dbg"].is<bool>()) cfg_touch_debug = doc["dbg"].as<bool>();
  if (doc["left"].is<bool>() && doc["left"].as<bool>() != g_state.show_left) {
    g_state.show_left = doc["left"].as<bool>();
    prefs.putBool("left", g_state.show_left);
    if (g_state.have_data) ui_on_state();
  }
  if (doc["lang"].is<const char*>()) {
    Lang l = strcmp(doc["lang"].as<const char*>(), "de") == 0 ? Lang::De : Lang::En;
    if (l != g_state.lang) {
      prefs.putUChar("lang", (uint8_t)l);
      restart = true;
    }
  }
  if (restart) {
    // Layout and static texts are built once; a reboot is the simplest correct rebuild.
    Serial.flush();
    delay(50);
    ESP.restart();
  }
}

static void handle_line(char* line) {
  JsonDocument doc;
  if (deserializeJson(doc, line) != DeserializationError::Ok) return;
  const char* t = doc["t"] | "";
  if (!strcmp(t, "hello")) {
    // A (re)connecting app starts from "on"; it sends "power" right after if needed.
    heard_from_host();
    host_says_off = false;
    if (!paired) {
      paired = true;
      prefs.putBool("paired", true);
    }
    send_hello();
  } else if (!strcmp(t, "state")) {
    // Heartbeats keep the link alive but never override a "power off".
    heard_from_host();
    apply_state(doc);
  } else if (!strcmp(t, "ping")) {
    heard_from_host();
    apply_clock(doc);
  } else if (!strcmp(t, "power")) {
    heard_from_host();
    host_says_off = !(doc["on"] | true);
    peek_until_ms = 0;
  } else if (!strcmp(t, "fuel")) {
    heard_from_host();
    apply_fuel(doc);
  } else if (!strcmp(t, "cfg")) {
    heard_from_host();
    apply_cfg(doc);
  }
}

static char rx_line[8192];
static size_t rx_len = 0;
static bool rx_overflow = false;

static bool touch_down = false;        // finger currently on the glass (set by touch_cb)
static uint32_t touch_down_since = 0;  // millis() when it went down

static void poll_serial() {
  // A state update rebuilds the detail and cost screens; doing that under a finger
  // deletes the pressed object and the tap is lost. Leave the bytes in the RX buffer
  // until the finger is lifted. Only for the length of a tap, though: a long press or a
  // controller that keeps reporting a finger must never cut the link to the app.
  if (touch_down && millis() - touch_down_since < 1500) return;
  while (Serial.available() > 0) {
    int c = Serial.read();
    if (c < 0) break;
    if (c == '\n') {
      if (!rx_overflow && rx_len > 0) {
        rx_line[rx_len] = 0;
        handle_line(rx_line);
      }
      rx_len = 0;
      rx_overflow = false;
    } else if (c != '\r') {
      if (rx_len < sizeof(rx_line) - 1) {
        rx_line[rx_len++] = (char)c;
      } else {
        rx_overflow = true;
      }
    }
  }
}

// ------------------------------------------------------------------ lvgl ---
static void flush_cb(lv_display_t* disp, const lv_area_t* area, uint8_t* px) {
  uint32_t w = lv_area_get_width(area);
  uint32_t h = lv_area_get_height(area);
  tft.pushImage(area->x1, area->y1, w, h, (const lgfx::rgb565_t*)px);
  lv_display_flush_ready(disp);
}

// Touch debug mode: a red dot follows the finger, coordinates on screen and over serial.
static void touch_debug(bool touched, int32_t x, int32_t y) {
  static lv_obj_t* dot = nullptr;
  static lv_obj_t* lbl = nullptr;
  static bool was = false;
  if (!cfg_touch_debug) {
    if (dot) {
      lv_obj_delete(dot);
      lv_obj_delete(lbl);
      dot = lbl = nullptr;
    }
    was = false;
    return;
  }
  if (!dot) {
    dot = lv_obj_create(lv_layer_top());
    lv_obj_remove_style_all(dot);
    lv_obj_set_size(dot, 14, 14);
    lv_obj_set_style_radius(dot, 7, 0);
    lv_obj_set_style_bg_opa(dot, LV_OPA_COVER, 0);
    lv_obj_set_style_bg_color(dot, lv_color_hex(0xFF0000), 0);
    lv_obj_remove_flag(dot, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_flag(dot, LV_OBJ_FLAG_HIDDEN);
    lbl = lv_label_create(lv_layer_top());
    lv_obj_set_style_bg_opa(lbl, LV_OPA_COVER, 0);
    lv_obj_set_style_bg_color(lbl, lv_color_hex(0xFFFF00), 0);
    lv_obj_set_style_text_color(lbl, lv_color_hex(0x000000), 0);
    lv_label_set_text(lbl, " touch debug ");
    lv_obj_align(lbl, LV_ALIGN_TOP_MID, 0, 0);
  }
  if (touched) {
    lv_obj_set_pos(dot, x - 7, y - 7);
    lv_obj_remove_flag(dot, LV_OBJ_FLAG_HIDDEN);
    lgfx::touch_point_t raw;
    int n = tft.getTouchRaw(&raw, 1);
    char buf[48];
    snprintf(buf, sizeof buf, " x%ld y%ld  raw %d,%d ", (long)x, (long)y, n ? raw.x : -1, n ? raw.y : -1);
    lv_label_set_text(lbl, buf);
    if (!was) Serial.printf("{\"t\":\"touch\",\"x\":%ld,\"y\":%ld,\"rx\":%d,\"ry\":%d}\n", (long)x, (long)y,
                            n ? raw.x : -1, n ? raw.y : -1);
  } else {
    lv_obj_add_flag(dot, LV_OBJ_FLAG_HIDDEN);
  }
  was = touched;
}

static void touch_cb(lv_indev_t*, lv_indev_data_t* data) {
  int32_t x = 0, y = 0;
  bool touched = tft.getTouch(&x, &y) > 0;
  if (touched && !touch_down) touch_down_since = millis();
  touch_down = touched;
  touch_debug(touched, x, y);
  if (touched && (current_bri == 0 || panel_asleep || swallow_touch)) {
    // First tap on a dark screen only wakes it; it must not press a button.
    if (!swallow_touch && !screen_should_be_on()) peek_until_ms = millis() + peek_ms();
    swallow_touch = true;
    data->state = LV_INDEV_STATE_RELEASED;
    return;
  }
  if (!touched) swallow_touch = false;
  if (ui_on_touch(touched, x, y)) {
    data->state = LV_INDEV_STATE_RELEASED;
    return;
  }
  if (touched) {
    data->point.x = x;
    data->point.y = y;
    data->state = LV_INDEV_STATE_PRESSED;
    if (peek_until_ms) peek_until_ms = millis() + peek_ms();
  } else {
    data->state = LV_INDEV_STATE_RELEASED;
  }
}

static uint32_t tick_cb() { return millis(); }

void setup() {
  Serial.setRxBufferSize(8192);
  Serial.begin(115200);
  Serial.setTxTimeoutMs(0);  // never stall the UI when no host is reading

  prefs.begin("rb", false);
  cfg_brightness = prefs.getUChar("bri", cfg_brightness);
  cfg_timeout_s = prefs.getUInt("timeout", cfg_timeout_s);
  cfg_rotation = prefs.getUChar("rot", cfg_rotation) & 3;
  g_state.lang = (Lang)prefs.getUChar("lang", (uint8_t)Lang::En);
  g_state.show_left = prefs.getBool("left", true);
  g_state.fuel.sort = (FuelSort)(prefs.getUChar("fsort", 0) & 1);
  paired = prefs.getBool("paired", false);

  tft.init();
  tft.setRotation(cfg_rotation);
  tft.setBrightness(0);
  tft.fillScreen(TFT_BLACK);

  lv_init();
  lv_tick_set_cb(tick_cb);
  int w = tft.width(), h = tft.height();
  lv_display_t* disp = lv_display_create(w, h);
  size_t buf_px = w * 40;
  void* buf1 = heap_caps_malloc(buf_px * 2, MALLOC_CAP_DMA | MALLOC_CAP_INTERNAL);
  void* buf2 = heap_caps_malloc(buf_px * 2, MALLOC_CAP_DMA | MALLOC_CAP_INTERNAL);
  lv_display_set_buffers(disp, buf1, buf2, buf_px * 2, LV_DISPLAY_RENDER_MODE_PARTIAL);
  lv_display_set_flush_cb(disp, flush_cb);

  lv_indev_t* indev = lv_indev_create();
  lv_indev_set_type(indev, LV_INDEV_TYPE_POINTER);
  lv_indev_set_read_cb(indev, touch_cb);

  ui_on_refresh_request = request_refresh;
  ui_on_fuel_sort = save_fuel_sort;
  ui_init((cfg_rotation & 1) == 1, paired);
  lv_timer_handler();
}

void loop() {
  poll_serial();
  static uint32_t last_tick = 0;
  if (millis() - last_tick >= 1000) {
    last_tick = millis();
    ui_tick();
  }
  update_power();
  if (!panel_asleep) {
    lv_timer_handler();
  } else {
    // Keep LVGL's timers (and the touch poll that wakes the screen) running at a lower rate.
    static uint32_t last = 0;
    if (millis() - last > 50) {
      last = millis();
      lv_timer_handler();
    }
  }
  delay(5);
}
