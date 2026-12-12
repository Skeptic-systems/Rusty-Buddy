// Headless renderer for the Rusty Buddy UI: draws screens into memory and
// writes PPM screenshots. Used to check layouts without the hardware.
//   sim <out_prefix> <landscape:0|1> <lang:en|de>
#include <lvgl.h>

#include <cstdio>
#include <cstring>
#include <ctime>

#include "../src/state.h"
#include "../src/ui.h"

AppState g_state;

// The display asks the app for a station map; the sim answers from sim/map-<w>x<h>.txt
// (first line "hx hy sx sy mpx", second line the line string).
static char map_id[40];
static int map_w, map_h;
static void map_request(const char* id, int w, int h) {
  snprintf(map_id, sizeof map_id, "%s", id);
  map_w = w;
  map_h = h;
  printf("map request %s %dx%d\n", id, w, h);
}
static void map_answer() {
  char path[64];
  snprintf(path, sizeof path, "map-%dx%d.txt", map_w, map_h);
  FILE* f = fopen(path, "rb");
  if (!f) {
    printf("no %s\n", path);
    return;
  }
  static char lines[16384];
  int hx, hy, sx, sy, mpx;
  if (fscanf(f, "%d %d %d %d %d ", &hx, &hy, &sx, &sy, &mpx) == 5 && fgets(lines, sizeof lines, f)) {
    lines[strcspn(lines, "\r\n")] = 0;
    MapAnswer m = {map_id, "", (int16_t)hx, (int16_t)hy, (int16_t)sx, (int16_t)sy, mpx, lines};
    ui_on_map(m);
  }
  fclose(f);
}

static uint32_t g_ms = 0;
uint32_t millis() { return g_ms; }

static int W, H;
static uint16_t* fb;
static int touch_x = -1, touch_y = -1;

static void flush_cb(lv_display_t* d, const lv_area_t* a, uint8_t* px) {
  const uint16_t* p = (const uint16_t*)px;
  for (int y = a->y1; y <= a->y2; y++)
    for (int x = a->x1; x <= a->x2; x++) fb[y * W + x] = *p++;
  lv_display_flush_ready(d);
}

static void touch_cb(lv_indev_t*, lv_indev_data_t* data) {
  if (ui_on_touch(touch_x >= 0, touch_x, touch_y)) {
    data->state = LV_INDEV_STATE_RELEASED;
    return;
  }
  if (touch_x >= 0) {
    data->point.x = touch_x;
    data->point.y = touch_y;
    data->state = LV_INDEV_STATE_PRESSED;
  } else {
    data->state = LV_INDEV_STATE_RELEASED;
  }
}

static void run(int ms) {
  for (int t = 0; t < ms; t += 5) {
    g_ms += 5;
    lv_timer_handler();
  }
}

static void shot(const char* path) {
  run(400);
  lv_refr_now(nullptr);
  FILE* f = fopen(path, "wb");
  fprintf(f, "P6 %d %d 255\n", W, H);
  for (int i = 0; i < W * H; i++) {
    uint16_t c = fb[i];
    unsigned char rgb[3] = {(unsigned char)(((c >> 11) & 0x1f) << 3), (unsigned char)(((c >> 5) & 0x3f) << 2),
                            (unsigned char)((c & 0x1f) << 3)};
    fwrite(rgb, 1, 3, f);
  }
  fclose(f);
}

static void tap(int x, int y) {
  touch_x = x;
  touch_y = y;
  run(120);
  touch_x = -1;
  run(400);
}

// Finger down at (x, y0), drag to y1, lift.
static void swipe(int x, int y0, int y1) {
  touch_x = x;
  for (int i = 0; i <= 10; i++) {
    touch_y = y0 + (y1 - y0) * i / 10;
    run(20);
  }
  touch_x = -1;
  run(600);
}

static void provider(Provider& p, const char* id, const char* name, const char* plan, uint32_t color, int u0,
                     int u1, int64_t now, bool ok = true, const char* err = "") {
  strcpy(p.id, id);
  strcpy(p.name, name);
  strcpy(p.plan, plan);
  strcpy(p.account, "Jonas");
  strcpy(p.error, err);
  p.color = color;
  p.ok = ok;
  p.updated = now - 90;
  p.cost30 = 22690;
  p.window_count = 3;
  bool de = g_state.lang == Lang::De;
  strcpy(p.windows[0].label, de ? "5 Std" : "5h");
  p.windows[0].used = u0;
  p.windows[0].reset = now + 2 * 3600 + 13 * 60;
  strcpy(p.windows[1].label, de ? "Woche" : "Week");
  p.windows[1].used = u1;
  p.windows[1].reset = now + 3 * 86400 + 4 * 3600;
  strcpy(p.windows[2].label, de ? "Opus Woche" : "Opus Week");
  p.windows[2].used = 9;
  p.windows[2].reset = now + 3 * 86400 + 4 * 3600;
}

int main(int argc, char** argv) {
  const char* out = argc > 1 ? argv[1] : "shot";
  bool landscape = argc > 2 ? atoi(argv[2]) != 0 : true;
  g_state.lang = (argc > 3 && !strcmp(argv[3], "de")) ? Lang::De : Lang::En;
  W = landscape ? 320 : 240;
  H = landscape ? 240 : 320;
  fb = new uint16_t[W * H];

  lv_init();
  lv_tick_set_cb(millis);
  lv_display_t* disp = lv_display_create(W, H);
  static uint16_t buf[320 * 40];
  lv_display_set_buffers(disp, buf, nullptr, sizeof buf, LV_DISPLAY_RENDER_MODE_PARTIAL);
  lv_display_set_flush_cb(disp, flush_cb);
  lv_indev_t* indev = lv_indev_create();
  lv_indev_set_type(indev, LV_INDEV_TYPE_POINTER);
  lv_indev_set_read_cb(indev, touch_cb);

  ui_init(landscape, false);
  char path[256];
  run(600);
  snprintf(path, sizeof path, "%s-0a-search.ppm", out);
  shot(path);
  run(6500);  // unpaired: the setup screen slides in
  snprintf(path, sizeof path, "%s-0b-setup.ppm", out);
  shot(path);
  ui_set_link(LinkState::Connected);  // app answers
  run(300);
  snprintf(path, sizeof path, "%s-0c-found.ppm", out);
  shot(path);
  run(2500);

  int64_t now = 1796940000;
  g_state.epoch_base = now;
  g_state.tz_offset = 3600;
  g_state.clock_valid = true;
  g_state.provider_count = 2;
  provider(g_state.providers[0], "claude", "Claude", "Pro", 0xD97757, 47, 16, now);
  provider(g_state.providers[1], "codex", "Codex", "Plus", 0x20A8B0, 82, 93, now);
  g_state.have_data = true;
  g_state.layout_rev = 1;
  ui_set_link(LinkState::Connected);
  ui_on_state();
  // cost history
  CostData& c = g_state.cost;
  c.valid = true;
  c.today = 423;
  c.week = 6027;
  c.month = 22812;
  strcpy(c.x_labels[0], g_state.lang == Lang::De ? "28.11." : "Nov 28");
  strcpy(c.x_labels[1], g_state.lang == Lang::De ? "05.12." : "Dec 5");
  strcpy(c.x_labels[2], g_state.lang == Lang::De ? "Heute" : "Today");
  c.series_count = 2;
  strcpy(c.series[0].name, "Claude");
  c.series[0].color = 0xD97757;
  c.series[0].month = 22690;
  strcpy(c.series[1].name, "Codex");
  c.series[1].color = 0x20A8B0;
  c.series[1].month = 122;
  const int32_t claude[COST_DAYS] = {640, 1210, 0, 380, 2210, 1730, 950, 0, 120, 1400, 2650, 880, 1310, 423};
  const int32_t codex[COST_DAYS] = {0, 20, 0, 0, 35, 0, 0, 0, 0, 12, 40, 0, 15, 0};
  memcpy(c.series[0].days, claude, sizeof claude);
  memcpy(c.series[1].days, codex, sizeof codex);
  ui_on_state();
  snprintf(path, sizeof path, "%s-1-home.ppm", out);
  shot(path);
  g_state.show_left = false;  // gauges show what is used
  ui_on_state();
  snprintf(path, sizeof path, "%s-1b-home-used.ppm", out);
  shot(path);
  g_state.show_left = true;
  ui_on_state();

  swipe(W / 2, H - 6, H - 120);  // up from the bottom edge: app launcher
  snprintf(path, sizeof path, "%s-6-launcher.ppm", out);
  shot(path);
  swipe(W / 2, 80, 200);  // down: back to the tracker
  snprintf(path, sizeof path, "%s-7-back.ppm", out);
  shot(path);

  // fuel app: before the app sent a place, then with prices
  swipe(W / 2, H - 6, H - 120);
  tap(landscape ? 160 : 176, landscape ? 112 : 107);  // "Fuel" tile
  snprintf(path, sizeof path, "%s-8a-fuel-empty.ppm", out);
  shot(path);
  {
    FuelData& f = g_state.fuel;
    f.received = true;
    f.set = true;
    strcpy(f.place, "Langwieder Hauptstr. 10");
    strcpy(f.petrol, "E5");
    f.radius = 5;
    f.updated = now - 120;
    const struct {
      const char* n;
      const char* a;
      int d;
      bool o;
      int di, b;
    } st[] = {{"ARAL", "Bodenseestr. 252", 8, true, 1689, 1799},
              {"Shell", "Verdistr. 141", 14, true, 1659, 1779},
              {"JET", "Landsberger Str. 448", 21, true, 1639, 1749},
              {"Total", "Am Knie 6", 27, true, 1669, 1769},
              {"star", "Pasinger Str. 3", 33, false, 1649, 1759},
              {"Esso", "Fürstenrieder Str. 270", 39, true, 1699, 1819},
              {"Tankstelle Müller Söhne", "Lochhausener Str. 21", 44, true, 1679, 0}};
    f.count = sizeof st / sizeof st[0];
    for (int i = 0; i < f.count; i++) {
      snprintf(f.st[i].id, sizeof f.st[i].id, "st-%d", i);
      strcpy(f.st[i].name, st[i].n);
      strcpy(f.st[i].street, st[i].a);
      f.st[i].dist = st[i].d;
      f.st[i].open = st[i].o;
      f.st[i].diesel = st[i].di;
      f.st[i].petrol = st[i].b;
    }
    // a typical day: dear in the morning, cheaper in the evening, gaps at first
    for (int i = 0; i < FUEL_SLOTS; i++) {
      int hour = (14 + i / 2) % 24;  // slot 0 = 24 h ago
      int base = (hour >= 20 || hour < 1) ? 0 : (hour < 6 ? 60 : (hour < 12 ? 90 - (hour - 6) * 8 : 40 - (hour - 12) * 3));
      f.hist_petrol[i] = i < 6 ? 0 : 1749 + base + (i % 3) * 4;
      f.hist_diesel[i] = i < 6 ? 0 : 1639 + base - 10 + (i % 4) * 3;
    }
    f.sort = FuelSort::Petrol;
    ui_on_fuel();
  }
  snprintf(path, sizeof path, "%s-8b-fuel.ppm", out);
  shot(path);
  tap(W * 3 / 4, 72);  // Diesel tile: sort by diesel
  snprintf(path, sizeof path, "%s-8c-fuel-diesel.ppm", out);
  shot(path);
  // a station's sketch map: waiting, half drawn, done
  ui_on_map_request = map_request;
  tap(60, landscape ? 120 : 128);  // first row
  snprintf(path, sizeof path, "%s-8f-map-wait.ppm", out);
  shot(path);
  map_answer();
  run(300);
  lv_refr_now(nullptr);
  snprintf(path, sizeof path, "%s-8g-map-drawing.ppm", out);
  shot(path);
  run(2000);
  snprintf(path, sizeof path, "%s-8h-map.ppm", out);
  shot(path);
  tap(20, 20);  // back
  run(400);
  tap(W - 73, H - 16);  // trend button (left of the apps button)
  snprintf(path, sizeof path, "%s-8d-trend.ppm", out);
  shot(path);
  tap(20, 20);  // back
  swipe(W / 2, H - 6, H - 120);
  snprintf(path, sizeof path, "%s-8e-launcher-fuel.ppm", out);
  shot(path);
  tap(landscape ? 58 : 63, landscape ? 112 : 107);  // "Usage" tile: back to the tracker
  run(400);

  // time tracking: empty, customers, running, the customer list, switching, stopping
  swipe(W / 2, H - 6, H - 120);
  tap(landscape ? 262 : 63, landscape ? 112 : 219);  // "Time" tile
  snprintf(path, sizeof path, "%s-9a-time-empty.ppm", out);
  shot(path);
  {
    TimeData& t = g_state.time;
    t.received = true;
    const struct {
      const char* n;
      int icon, open, today;
    } cs[] = {{"Acme GmbH", 1, 14 * 3600 + 30 * 60, 2 * 3600 + 10 * 60},
              {"Bäckerei Huber", 7, 3 * 3600 + 5 * 60, 0},
              {"Studio Nord", 8, 45 * 60, 45 * 60},
              {"Waldkita Sonnenschein e.V.", 6, 0, 0},
              {"Code & Co", 4, 6 * 3600, 0},
              {"Privat", 3, 20 * 60, 20 * 60},
              {"Musikschule", 14, 0, 0}};
    t.count = sizeof cs / sizeof cs[0];
    for (int i = 0; i < t.count; i++) {
      snprintf(t.c[i].id, sizeof t.c[i].id, "c%d", i);
      snprintf(t.c[i].name, sizeof t.c[i].name, "%s", cs[i].n);
      t.c[i].icon = cs[i].icon;
      t.c[i].open = cs[i].open;
      t.c[i].today = cs[i].today;
      t.c[i].bill_at = 0;
    }
    t.c[0].bill_at = now - 9 * 86400;
    t.c[0].bill_secs = 22 * 3600 + 15 * 60;
    strcpy(t.last, "c0");
    ui_on_time();
  }
  snprintf(path, sizeof path, "%s-9b-time.ppm", out);
  shot(path);
  ui_on_time_action = [](bool start, const char* c) { printf("time %s %s\n", start ? "start" : "stop", c); };
  const int bx = landscape ? 239 : 120, by = landscape ? 126 : 210;
  tap(bx, by);  // start
  for (int i = 0; i < 83; i++) {
    run(1000);
    ui_tick();
  }
  snprintf(path, sizeof path, "%s-9c-time-running.ppm", out);
  shot(path);
  tap(landscape ? 80 : 60, landscape ? 120 : 88);  // the customer card: list
  snprintf(path, sizeof path, "%s-9d-customers.ppm", out);
  shot(path);
  tap(landscape ? 159 : 177, 89);  // second customer
  snprintf(path, sizeof path, "%s-9e-time-other.ppm", out);
  shot(path);
  tap(bx, by);  // start for this one: the first one stops
  for (int i = 0; i < 12; i++) {
    run(1000);
    ui_tick();
  }
  tap(bx, by);  // stop
  run(300);
  snprintf(path, sizeof path, "%s-9f-time-stopped.ppm", out);
  shot(path);
  tap(bx, by);  // start again
  run(1000);
  ui_tick();
  swipe(W / 2, H - 6, H - 120);
  snprintf(path, sizeof path, "%s-9g-launcher-time.ppm", out);
  shot(path);
  tap(landscape ? 58 : 63, landscape ? 112 : 107);  // back to Usage
  run(400);

  tap(W - 117, H - 16);  // "$" button in the footer (left of refresh and apps)
  snprintf(path, sizeof path, "%s-5-costs.ppm", out);
  shot(path);
  tap(20, 20);  // back
  run(400);

  // open Claude's detail page
  tap(landscape ? 70 : 120, landscape ? 120 : 100);
  snprintf(path, sizeof path, "%s-2-detail.ppm", out);
  shot(path);
  tap(20, 20);  // back

  // error state + single provider
  g_state.provider_count = 1;
  provider(g_state.providers[0], "claude", "Claude", "Max 20x", 0xD97757, 12, 4, now, false,
           g_state.lang == Lang::De ? "Login abgelaufen" : "Login expired");
  g_state.layout_rev = 2;
  ui_on_state();
  snprintf(path, sizeof path, "%s-3-single-error.ppm", out);
  shot(path);

  ui_set_link(LinkState::PcSleeping);
  snprintf(path, sizeof path, "%s-4-sleeping.ppm", out);
  shot(path);
  return 0;
}
