// Rusty Buddy screen: a warm, low-glare dashboard for AI usage limits.
//
// Search: shown until the app answers; the buddy looks left and right for it.
// Setup:  first boot without the app: where to get it (QR code + link), "OK" goes to Search.
// Home:   header (buddy + mood + clock), one card per provider, footer (link, costs, refresh)
// Detail: tap a card to see every limit window of that provider with its reset time.
// Costs:  the "$" button: estimated API value per day for the last two weeks.
// Apps:   swipe up from the bottom edge of Home: a launcher with one tile per app. The usage
//         tracker (Home) is the first app and always the one shown after start.

#include "ui.h"

#include <Arduino.h>
#include <ctype.h>
#include <math.h>

#include "fonts/fonts.h"
#include "state.h"
#include "version.h"

void (*ui_on_refresh_request)() = nullptr;

// ---------------------------------------------------------------- palette ---
namespace pal {
constexpr uint32_t BG = 0x1B1714;
constexpr uint32_t CARD = 0x28211B;
constexpr uint32_t CARD_EDGE = 0x3B3028;
constexpr uint32_t TRACK = 0x3A3029;
constexpr uint32_t TEXT = 0xF4EADF;
constexpr uint32_t MUTED = 0xAA9B8C;
constexpr uint32_t FAINT = 0x6B5E53;
constexpr uint32_t AMBER = 0xE8B04B;
constexpr uint32_t RED = 0xE36D5C;
constexpr uint32_t GREEN = 0x8CC49A;
constexpr uint32_t PEACH = 0xF2B98E;
constexpr uint32_t COCOA = 0x3A2A20;
}  // namespace pal

static lv_color_t C(uint32_t hex) { return lv_color_hex(hex); }

// ---------------------------------------------------------------- strings ---
enum Str {
  S_TITLE,
  S_MOOD_CHILL,
  S_MOOD_GOOD,
  S_MOOD_SLOW,
  S_MOOD_MAXED,
  S_MOOD_SLEEP,
  S_MOOD_WAIT,
  S_LINK_WAIT,
  S_LINK_OK,
  S_LINK_LOST,
  S_LINK_SLEEP,
  S_UPDATED,
  S_JUST_NOW,
  S_AGO,
  S_RESET_IN,
  S_RESETS_AT,
  S_WAIT_TITLE,
  S_WAIT_BODY,
  S_NO_LIMITS,
  S_ACCOUNT,
  S_UNKNOWN,
  S_NONE_TITLE,
  S_NONE_BODY,
  S_SEARCH_TITLE,
  S_SEARCH_BODY,
  S_GET_APP,
  S_SETUP_TITLE,
  S_SETUP_BODY,
  S_SETUP_OK,
  S_FOUND_TITLE,
  S_FOUND_BODY,
  S_COSTS,
  S_API_VALUE,
  S_TODAY,
  S_7D,
  S_30D,
  S_COST_30,
  S_AVG_DAY,
  S_NOW,
  S_APPS,
  S_APP_TRACKER,
  S_LEFT,
  S_COUNT
};

static const char* const STR_EN[S_COUNT] = {
    "Rusty Buddy",
    "All cozy",
    "Going well",
    "Easy does it",
    "Taking a break",
    "Zzz...",
    "Waiting for PC",
    "Waiting for app",
    "Connected",
    "PC offline",
    "PC sleeping",
    "Updated",
    "just now",
    "ago",
    "Reset in",
    "resets",
    "One moment",
    "Reading your usage...",
    "No limits reported",
    "Account",
    "unknown",
    "Nothing to watch",
    "No Claude Code or Codex login\nwas found on this PC.",
    "Looking for the app",
    "Make sure Rusty Buddy is running on your computer.",
    "Get the app",
    "Get the app",
    "Scan or visit:",
    "Done",
    "Found you!",
    "Getting your usage...",
    "Costs",
    "API value",
    "Today",
    "7 days",
    "30 days",
    "API value, 30 days",
    "avg %s/day",
    "now",
    "Apps",
    "Usage",
    "left",
};

static const char* const STR_DE[S_COUNT] = {
    "Rusty Buddy",
    "Alles gemütlich",
    "Läuft gut",
    "Langsam machen",
    "Kurze Pause",
    "Zzz...",
    "Warte auf PC",
    "Warte auf App",
    "Verbunden",
    "PC offline",
    "PC schläft",
    "Stand",
    "gerade eben",
    "her",
    "Reset in",
    "Reset",
    "Einen Moment",
    "Lese deine Nutzung...",
    "Keine Limits gemeldet",
    "Konto",
    "unbekannt",
    "Nichts zu sehen",
    "Auf diesem PC wurde kein Login für\nClaude Code oder Codex gefunden.",
    "Suche die App",
    "Stell sicher, dass Rusty Buddy auf deinem Computer läuft.",
    "App holen",
    "Hol dir die App",
    "Scannen oder öffnen:",
    "Fertig",
    "Gefunden!",
    "Hole deine Nutzung...",
    "Kosten",
    "API-Wert",
    "Heute",
    "7 Tage",
    "30 Tage",
    "API-Wert, 30 Tage",
    "Schnitt %s/Tag",
    "jetzt",
    "Apps",
    "Nutzung",
    "übrig",
};

static const char* tr(Str s) {
  return (g_state.lang == Lang::De ? STR_DE : STR_EN)[s];
}

// ---------------------------------------------------------------- helpers ---
static lv_obj_t* box(lv_obj_t* parent) {
  lv_obj_t* o = lv_obj_create(parent);
  lv_obj_remove_style_all(o);
  lv_obj_remove_flag(o, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_remove_flag(o, LV_OBJ_FLAG_SCROLLABLE);
  return o;
}

static lv_obj_t* label(lv_obj_t* parent, const lv_font_t* font, uint32_t color, const char* text = "") {
  lv_obj_t* l = lv_label_create(parent);
  lv_obj_set_style_text_font(l, font, 0);
  lv_obj_set_style_text_color(l, C(color), 0);
  lv_label_set_text(l, text);
  return l;
}

static lv_obj_t* dot(lv_obj_t* parent, int size, uint32_t color) {
  lv_obj_t* d = box(parent);
  lv_obj_set_size(d, size, size);
  lv_obj_set_style_radius(d, LV_RADIUS_CIRCLE, 0);
  lv_obj_set_style_bg_opa(d, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(d, C(color), 0);
  return d;
}

// Square-ish touch button with a symbol or short text in the middle.
static constexpr int BTN_RADIUS = 6;
static lv_obj_t* icon_button(lv_obj_t* parent, int w, int h, const lv_font_t* font, uint32_t color,
                             const char* text, lv_event_cb_t cb) {
  lv_obj_t* b = lv_obj_create(parent);
  lv_obj_remove_style_all(b);
  lv_obj_set_size(b, w, h);
  lv_obj_set_style_radius(b, BTN_RADIUS, 0);
  lv_obj_set_style_bg_opa(b, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(b, C(pal::CARD), 0);
  lv_obj_set_style_bg_color(b, C(pal::CARD_EDGE), LV_STATE_PRESSED);
  lv_obj_set_style_border_width(b, 1, 0);
  lv_obj_set_style_border_color(b, C(pal::CARD_EDGE), 0);
  lv_obj_set_ext_click_area(b, 8);
  lv_obj_add_event_cb(b, cb, LV_EVENT_CLICKED, nullptr);
  lv_obj_center(label(b, font, color, text));
  return b;
}

static lv_obj_t* make_bar(lv_obj_t* parent, int height) {
  lv_obj_t* b = lv_bar_create(parent);
  lv_obj_remove_style_all(b);
  lv_obj_remove_flag(b, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_size(b, LV_PCT(100), height);
  lv_obj_set_style_bg_opa(b, LV_OPA_COVER, LV_PART_MAIN);
  lv_obj_set_style_bg_color(b, C(pal::TRACK), LV_PART_MAIN);
  lv_obj_set_style_radius(b, height / 2, LV_PART_MAIN);
  lv_obj_set_style_bg_opa(b, LV_OPA_COVER, LV_PART_INDICATOR);
  lv_obj_set_style_radius(b, height / 2, LV_PART_INDICATOR);
  lv_obj_set_style_anim_duration(b, 600, LV_PART_MAIN);
  lv_bar_set_range(b, 0, 100);
  return b;
}

// Traffic light for how full a limit is.
static constexpr int LEVEL_WARN = 60;
static constexpr int LEVEL_HIGH = 85;
static uint32_t level_color(int used) {
  if (used >= LEVEL_HIGH) return pal::RED;
  if (used >= LEVEL_WARN) return pal::AMBER;
  return pal::GREEN;
}

// What a gauge or bar shows for a window that is `used` percent full: the part that
// is left (default) or the part that is used, as the app is set. Colours always follow
// how full the limit is.
static int shown_value(int used) {
  if (used < 0) return -1;
  used = min(used, 100);
  return g_state.show_left ? 100 - used : used;
}

// --------------------------------------------------------------- drawing ---
// Gauges run clockwise over 270 degrees, from bottom left (135) to bottom right (45).
static constexpr int GAUGE_START = 135;
static constexpr int GAUGE_SWEEP = 270;

static int32_t gauge_angle(int pct) { return GAUGE_START + GAUGE_SWEEP * pct / 100; }

static lv_point_t polar(lv_point_t c, int32_t r, int32_t deg) {
  deg %= 360;
  return {c.x + ((r * lv_trigo_cos(deg)) >> LV_TRIGO_SHIFT), c.y + ((r * lv_trigo_sin(deg)) >> LV_TRIGO_SHIFT)};
}

static void draw_arc(lv_layer_t* layer, lv_point_t c, int32_t r, int32_t w, int32_t from, int32_t to,
                     uint32_t color, lv_opa_t opa, bool rounded) {
  if (to - from < 1) return;
  lv_draw_arc_dsc_t a;
  lv_draw_arc_dsc_init(&a);
  a.center = c;
  a.radius = r;
  a.width = w;
  a.start_angle = from % 360;
  a.end_angle = to % 360;
  a.color = C(color);
  a.opa = opa;
  a.rounded = rounded;
  lv_draw_arc(layer, &a);
}

static void draw_line(lv_layer_t* layer, lv_point_t p1, lv_point_t p2, int32_t w, uint32_t color, lv_opa_t opa) {
  lv_draw_line_dsc_t l;
  lv_draw_line_dsc_init(&l);
  l.p1.x = p1.x;
  l.p1.y = p1.y;
  l.p2.x = p2.x;
  l.p2.y = p2.y;
  l.width = w;
  l.color = C(color);
  l.opa = opa;
  l.round_start = 1;
  l.round_end = 1;
  lv_draw_line(layer, &l);
}

static void draw_disc(lv_layer_t* layer, lv_point_t c, int32_t r, uint32_t color, lv_opa_t opa) {
  lv_draw_rect_dsc_t d;
  lv_draw_rect_dsc_init(&d);
  d.bg_color = C(color);
  d.bg_opa = opa;
  d.radius = LV_RADIUS_CIRCLE;
  lv_area_t a = {c.x - r, c.y - r, c.x + r, c.y + r};
  lv_draw_rect(layer, &d, &a);
}

static lv_point_t area_center(const lv_area_t& a) { return {(a.x1 + a.x2) / 2, (a.y1 + a.y2) / 2}; }

// Usage gauge, drawn like a marker on a ruler: the track hints the green/amber/red zones
// and is notched every 10 %, the filled part takes the colour of its level with a light
// edge, and a dot with a soft halo marks the current value.
static constexpr int GAUGE_WIDTH = 8;

static void gauge_draw_cb(lv_event_t* e) {
  lv_obj_t* obj = (lv_obj_t*)lv_event_get_target(e);
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t box_a;
  lv_obj_get_coords(obj, &box_a);
  const lv_point_t c = area_center(box_a);
  const int32_t w = GAUGE_WIDTH;
  const int32_t r = lv_area_get_width(&box_a) / 2 - 4;  // outer edge; room for the halo
  const int32_t mid = r - w / 2;
  const int used = (int)(intptr_t)lv_obj_get_user_data(obj);  // < 0: unknown
  const int shown = shown_value(used);

  // zone track; when it shows what is left, red sits at the empty end
  const bool left = g_state.show_left;
  const int zones[4] = {0, left ? 100 - LEVEL_HIGH : LEVEL_WARN, left ? 100 - LEVEL_WARN : LEVEL_HIGH, 100};
  for (int z = 0; z < 3; z++) {
    const uint32_t zc = left ? level_color(100 - zones[z + 1]) : level_color(zones[z]);
    draw_arc(layer, c, r, w, gauge_angle(zones[z]), gauge_angle(zones[z + 1]), zc, LV_OPA_30, false);
  }
  // notches across the empty track
  for (int t = 10; t < 100; t += 10) {
    if (shown >= 0 && t <= shown + 3) continue;
    int32_t a = gauge_angle(t);
    draw_line(layer, polar(c, r + 1, a), polar(c, r - w - 1, a), 2, pal::CARD, LV_OPA_COVER);
  }
  if (used < 0) return;

  const uint32_t col = level_color(used);
  const int32_t end = gauge_angle(shown);
  draw_arc(layer, c, r, w, GAUGE_START, max<int32_t>(end, GAUGE_START + 2), col, LV_OPA_COVER, true);
  // light edge along the outside, like the bright caps on the cost bars
  draw_arc(layer, c, r, 2, GAUGE_START + 3, end - 2, lv_color_to_u32(lv_color_lighten(C(col), LV_OPA_40)) & 0xFFFFFF,
           LV_OPA_70, true);
  const lv_point_t knob = polar(c, mid, end);
  draw_disc(layer, knob, w / 2 + 4, col, LV_OPA_30);
  draw_disc(layer, knob, w / 2 + 1, col, LV_OPA_COVER);
  draw_disc(layer, knob, 2, pal::TEXT, LV_OPA_COVER);
}

// ------------------------------------------------------------ tool marks ---
// Small logo next to a tool's name: Claude's spark, Codex's prompt, a dot for anything
// else. A red dot in the corner flags a tool whose last reading failed.
enum class MarkKind : uint8_t { Dot, Claude, Codex };

static bool starts_with_nocase(const char* s, const char* prefix) {
  for (; *prefix; s++, prefix++) {
    if (tolower((unsigned char)*s) != *prefix) return false;
  }
  return true;
}

static MarkKind mark_kind(const char* id) {
  if (starts_with_nocase(id, "claude")) return MarkKind::Claude;
  if (starts_with_nocase(id, "codex")) return MarkKind::Codex;
  return MarkKind::Dot;
}

static void mark_draw_cb(lv_event_t* e) {
  lv_obj_t* obj = (lv_obj_t*)lv_event_get_target(e);
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t a;
  lv_obj_get_coords(obj, &a);
  const uintptr_t ud = (uintptr_t)lv_obj_get_user_data(obj);
  const MarkKind kind = (MarkKind)(ud & 0xFF);
  const bool failed = ud & 0x100;
  const uint32_t color = lv_color_to_u32(lv_obj_get_style_bg_color(obj, 0)) & 0xFFFFFF;
  const int32_t s = lv_area_get_width(&a);
  const lv_point_t c = area_center(a);

  switch (kind) {
    case MarkKind::Claude: {
      // Spark: rays of uneven length around a small core, like a hand-drawn asterisk.
      static const uint8_t len[12] = {100, 72, 90, 66, 96, 78, 100, 70, 88, 76, 94, 68};
      const int32_t r = s / 2;
      const int32_t w = 2;
      for (int i = 0; i < 12; i++) {
        int32_t deg = i * 30 + (i & 1 ? 8 : 0) + 270;
        draw_line(layer, polar(c, r / 5, deg), polar(c, (r - w / 2) * len[i] / 100, deg), w, color, LV_OPA_COVER);
      }
      draw_disc(layer, c, max<int32_t>(2, s / 8), color, LV_OPA_COVER);
      break;
    }
    case MarkKind::Codex: {
      // Prompt in a rounded tile: ">_".
      lv_draw_rect_dsc_t r;
      lv_draw_rect_dsc_init(&r);
      r.bg_color = C(color);
      r.radius = s / 3;
      lv_draw_rect(layer, &r, &a);
      const int32_t lw = 2;
      const int32_t h = s * 2 / 9;  // half height of the chevron
      const lv_point_t p1 = {a.x1 + s * 22 / 100, c.y - h};
      const lv_point_t p2 = {a.x1 + s * 44 / 100, c.y};
      const lv_point_t p3 = {a.x1 + s * 22 / 100, c.y + h};
      draw_line(layer, p1, p2, lw, pal::BG, LV_OPA_COVER);
      draw_line(layer, p2, p3, lw, pal::BG, LV_OPA_COVER);
      draw_line(layer, {a.x1 + s * 54 / 100, c.y + h}, {a.x1 + s * 78 / 100, c.y + h}, lw, pal::BG, LV_OPA_COVER);
      break;
    }
    default:
      draw_disc(layer, c, s / 3, color, LV_OPA_COVER);
      break;
  }
  if (failed) {
    lv_point_t corner = {a.x2 - s / 6, a.y2 - s / 6};
    draw_disc(layer, corner, s / 5 + 1, pal::BG, LV_OPA_COVER);
    draw_disc(layer, corner, s / 5, pal::RED, LV_OPA_COVER);
  }
}

static lv_obj_t* make_mark(lv_obj_t* parent, int size) {
  lv_obj_t* m = box(parent);
  lv_obj_set_size(m, size, size);
  lv_obj_add_event_cb(m, mark_draw_cb, LV_EVENT_DRAW_MAIN, nullptr);
  return m;
}

static void mark_set(lv_obj_t* m, const char* id, uint32_t color, bool ok) {
  // Colour rides along as an (undrawn) style value, kind and state in the user data.
  lv_obj_set_style_bg_color(m, C(color), 0);
  lv_obj_set_user_data(m, (void*)(uintptr_t)((uintptr_t)mark_kind(id) | (ok ? 0 : 0x100)));
  lv_obj_invalidate(m);
}

static lv_obj_t* mark(lv_obj_t* parent, int size, const char* id, uint32_t color, bool ok = true) {
  lv_obj_t* m = make_mark(parent, size);
  mark_set(m, id, color, ok);
  return m;
}

static void gauge_anim_cb(void* obj, int32_t v) {
  lv_obj_set_user_data((lv_obj_t*)obj, (void*)(intptr_t)v);
  lv_obj_invalidate((lv_obj_t*)obj);
}

static lv_obj_t* make_gauge(lv_obj_t* parent, int size) {
  lv_obj_t* g = box(parent);
  lv_obj_set_size(g, size, size);
  lv_obj_set_user_data(g, (void*)(intptr_t)-1);
  lv_obj_add_event_cb(g, gauge_draw_cb, LV_EVENT_DRAW_MAIN, nullptr);
  return g;
}

static void gauge_set(lv_obj_t* g, int used) {
  int cur = (int)(intptr_t)lv_obj_get_user_data(g);
  lv_anim_delete(g, gauge_anim_cb);
  if (used < 0 || cur < 0 || cur == used) {
    gauge_anim_cb(g, used);
    return;
  }
  lv_anim_t a;
  lv_anim_init(&a);
  lv_anim_set_var(&a, g);
  lv_anim_set_exec_cb(&a, gauge_anim_cb);
  lv_anim_set_values(&a, cur, used);
  lv_anim_set_duration(&a, 600);
  lv_anim_set_path_cb(&a, lv_anim_path_ease_out);
  lv_anim_start(&a);
}

// App icon of the usage tracker: a warm tile with a three-zone dial and a needle.
static void tracker_icon_draw_cb(lv_event_t* e) {
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  const int32_t s = lv_area_get_width(&a);
  lv_point_t c = area_center(a);
  c.y += s / 12;
  const int32_t r = s * 7 / 20;
  const int32_t w = max<int32_t>(5, s / 9);
  const int zones[4] = {0, LEVEL_WARN, LEVEL_HIGH, 100};
  for (int z = 0; z < 3; z++) {
    int32_t from = gauge_angle(zones[z]) + (z ? 3 : 0);
    draw_arc(layer, c, r, w, from, gauge_angle(zones[z + 1]), level_color(zones[z] + 1), LV_OPA_COVER, z != 1);
  }
  // needle at about 70 %
  const lv_point_t tip = polar(c, r - w - 2, gauge_angle(70));
  draw_line(layer, c, tip, 4, pal::TEXT, LV_OPA_COVER);
  draw_disc(layer, c, w / 2 + 3, pal::PEACH, LV_OPA_COVER);
  draw_disc(layer, c, 2, pal::COCOA, LV_OPA_COVER);
}

static void fmt_duration(int64_t secs, char* out, size_t n) {
  if (secs < 60) {
    snprintf(out, n, "<1m");
  } else if (secs < 3600) {
    snprintf(out, n, "%dm", (int)(secs / 60));
  } else if (secs < 86400) {
    snprintf(out, n, "%dh %02dm", (int)(secs / 3600), (int)((secs % 3600) / 60));
  } else {
    snprintf(out, n, "%dd %dh", (int)(secs / 86400), (int)((secs % 86400) / 3600));
  }
}

static void fmt_reset(const UsageWindow& w, char* out, size_t n) {
  if (w.reset <= 0 || !g_state.clock_valid) {
    out[0] = 0;
    return;
  }
  int64_t left = w.reset - now_unix();
  if (left < 0) left = 0;
  char d[24];
  fmt_duration(left, d, sizeof d);
  snprintf(out, n, "%s %s", tr(S_RESET_IN), d);
}

static void fmt_clock(int64_t unix_s, char* out, size_t n) {
  int64_t local = unix_s + g_state.tz_offset;
  int64_t day = ((local % 86400) + 86400) % 86400;
  snprintf(out, n, "%02d:%02d", (int)(day / 3600), (int)((day % 3600) / 60));
}

static void fmt_ago(int64_t when, char* out, size_t n) {
  if (when <= 0 || !g_state.clock_valid) {
    out[0] = 0;
    return;
  }
  int64_t age = now_unix() - when;
  if (age < 0) age = 0;
  if (age < 60) {
    snprintf(out, n, "%s %s", tr(S_UPDATED), tr(S_JUST_NOW));
    return;
  }
  char d[24];
  fmt_duration(age, d, sizeof d);
  if (g_state.lang == Lang::De) {
    snprintf(out, n, "%s vor %s", tr(S_UPDATED), d);
  } else {
    snprintf(out, n, "%s %s %s", tr(S_UPDATED), d, tr(S_AGO));
  }
}

// Footer version: "now", "2m", "3h", "2d".
static void fmt_age_short(int64_t when, char* out, size_t n) {
  if (when <= 0 || !g_state.clock_valid) {
    out[0] = 0;
    return;
  }
  int64_t age = max<int64_t>(0, now_unix() - when);
  if (age < 60) {
    snprintf(out, n, "%s", tr(S_NOW));
  } else if (age < 3600) {
    snprintf(out, n, "%dm", (int)(age / 60));
  } else if (age < 86400) {
    snprintf(out, n, "%dh", (int)(age / 3600));
  } else {
    snprintf(out, n, "%dd", (int)(age / 86400));
  }
}

static void fmt_money(int32_t cents, char* out, size_t n) {
  if (cents < 0) cents = 0;
  if (cents >= 1000000) {
    snprintf(out, n, "$%d.%dk", (int)(cents / 100000), (int)((cents / 10000) % 10));
  } else if (cents >= 10000) {
    snprintf(out, n, "$%d", (int)((cents + 50) / 100));
  } else {
    snprintf(out, n, "$%d.%02d", (int)(cents / 100), (int)(cents % 100));
  }
}

// ------------------------------------------------------------------ buddy ---
// A little helper robot, drawn in one go so it can move smoothly: outlined head,
// ear bolts, an antenna whose light shows the mood, shiny eyes. Same design as the
// face in the desktop app. One timer (buddy_tick_cb) drives all idle motion.
enum class Mood { Happy, Excited, Neutral, Worried, Sleepy };

namespace bpal {
constexpr uint32_t PEACH_WARM = 0xF0A27E;
constexpr uint32_t PEACH_DEEP = 0xD98E66;
constexpr uint32_t PEACH_LIGHT = 0xFFDDC2;
constexpr uint32_t BLUSH = 0xE98A7A;
constexpr uint32_t TONGUE = 0xE8737A;
constexpr uint32_t MINT = 0x8CE0A6;
constexpr uint32_t SUN = 0xFFD26A;
constexpr uint32_t SLATE = 0x8E939C;
constexpr uint32_t DROP = 0x8FD3FF;
}  // namespace bpal

struct Buddy {
  lv_obj_t* face = nullptr;
  lv_obj_t* screen = nullptr;  // only animated while this screen is shown
  Mood mood = Mood::Sleepy;
  int size = 32;
  int look = 0;      // gaze, -100 (left) ..= 100 (right)
  bool closed = false;  // mid-blink
  uint32_t t = 0;    // animation clock in ms
  int hop = 0;       // px, negative = up
  int breath = 0;    // px
  int wiggle = 0;    // antenna spring, 0..100, decays
  int ping = 0;      // antenna light flash, 0..255, decays
  uint32_t excited_until = 0;  // lv_tick time; shows the excited face until then
};

static Buddy g_buddy;
static Buddy g_search_buddy;

static Mood buddy_shown_mood(const Buddy& b) {
  if (b.excited_until && (int32_t)(b.excited_until - lv_tick_get()) > 0) return Mood::Excited;
  return b.mood;
}

static void draw_box(lv_layer_t* layer, const lv_area_t& a, int32_t radius, uint32_t bg, lv_opa_t bg_opa,
                     int32_t border, uint32_t border_color) {
  lv_draw_rect_dsc_t d;
  lv_draw_rect_dsc_init(&d);
  d.radius = radius;
  d.bg_color = C(bg);
  d.bg_opa = bg_opa;
  if (border > 0) {
    d.border_width = border;
    d.border_color = C(border_color);
    d.border_opa = LV_OPA_COVER;
  }
  lv_draw_rect(layer, &d, &a);
}

static lv_area_t area_at(float cx, float cy, float w, float h) {
  return {(int32_t)lroundf(cx - w / 2), (int32_t)lroundf(cy - h / 2), (int32_t)lroundf(cx + w / 2) - 1,
          (int32_t)lroundf(cy + h / 2) - 1};
}

static lv_point_t pt(float x, float y) { return {(int32_t)lroundf(x), (int32_t)lroundf(y)}; }

static void buddy_draw_cb(lv_event_t* e) {
  lv_obj_t* obj = (lv_obj_t*)lv_event_get_target(e);
  const Buddy* b = (const Buddy*)lv_event_get_user_data(e);
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t a;
  lv_obj_get_coords(obj, &a);
  const float s = (float)lv_area_get_width(&a);
  const float ox = a.x1, oy = a.y1;
  const Mood mood = buddy_shown_mood(*b);
  const bool big = s >= 48;
  const int32_t line = max<int32_t>(1, lroundf(s * 0.032f));
  const float t = (float)b->t;

  // Head sits a little low so the antenna fits above it.
  const float cx = ox + s * 0.5f, cy = oy + s * 0.6f;
  const float w = s * 0.8f, h = s * 0.66f;
  const lv_area_t head = area_at(cx, cy, w, h);

  // antenna: follows the gaze, sways a little, springs after a hop or a tap
  const float sway = b->look / 100.0f * 0.35f + sinf(t * 0.0026f) * 0.06f +
                     b->wiggle / 100.0f * 0.55f * sinf(t * 0.022f);
  const float bx = cx, by = head.y1 + line;
  const float len = s * 0.19f;
  const lv_point_t tip = pt(bx + sinf(sway) * len, by - cosf(sway) * len);
  // An outlined stem: plain cocoa would vanish on the dark background.
  draw_line(layer, pt(bx, by), tip, line + 2, pal::COCOA, LV_OPA_COVER);
  draw_line(layer, pt(bx, by), tip, line, bpal::PEACH_DEEP, LV_OPA_COVER);
  uint32_t bulb = bpal::PEACH_LIGHT;
  switch (mood) {
    case Mood::Happy: bulb = bpal::MINT; break;
    case Mood::Excited: bulb = bpal::SUN; break;
    case Mood::Worried: bulb = pal::RED; break;
    case Mood::Sleepy: bulb = bpal::SLATE; break;
    default: break;
  }
  const int32_t br = max<int32_t>(2, lroundf(s * 0.055f));
  int glow = b->ping;
  if (mood == Mood::Happy) glow = max(glow, 50);
  if (mood == Mood::Excited) glow = max(glow, 90 + (int)(40 * sinf(t * 0.012f)));
  if (mood == Mood::Worried) glow = max(glow, 40 + (int)(40 * sinf(t * 0.008f)));
  if (glow > 0) draw_disc(layer, tip, br * 2, bulb, (lv_opa_t)min(glow, 200));
  draw_disc(layer, tip, br + line, pal::COCOA, LV_OPA_COVER);
  lv_opa_t bulb_opa = LV_OPA_COVER;
  if (mood == Mood::Sleepy) bulb_opa = (lv_opa_t)(150 + 60 * sinf(t * 0.0015f));
  draw_disc(layer, tip, br, bulb, bulb_opa);

  // ear bolts
  for (int side = -1; side <= 1; side += 2) {
    lv_area_t ear = area_at(cx + side * w * 0.5f, cy + s * 0.02f, s * 0.1f, s * 0.21f);
    draw_box(layer, ear, lroundf(s * 0.04f), bpal::PEACH_DEEP, LV_OPA_COVER, line, pal::COCOA);
  }

  // head with an outline, a shade along the chin and a glossy highlight
  const uint32_t skin = mood == Mood::Worried ? bpal::PEACH_WARM : pal::PEACH;
  draw_box(layer, head, lroundf(s * 0.21f), skin, LV_OPA_COVER, line, pal::COCOA);
  if (big) {
    lv_area_t shade = {head.x1 + (int32_t)(w * 0.14f), head.y2 - (int32_t)(h * 0.15f), head.x2 - (int32_t)(w * 0.14f),
                       head.y2 - (int32_t)(h * 0.07f)};
    draw_box(layer, shade, lroundf(s * 0.04f), bpal::PEACH_DEEP, 80, 0, 0);
    draw_box(layer, area_at(head.x1 + w * 0.27f, head.y1 + h * 0.15f, w * 0.26f, h * 0.1f), LV_RADIUS_CIRCLE,
             0xFFFFFF, 70, 0, 0);
    draw_disc(layer, pt(head.x1 + w * 0.47f, head.y1 + h * 0.13f), max<int32_t>(1, lroundf(s * 0.018f)), 0xFFFFFF, 80);
  }

  // eyes
  const float ew = s * 0.12f;
  const float open_h = mood == Mood::Excited ? s * 0.19f : s * 0.17f;
  const float gaze = b->look / 100.0f * w * 0.08f;
  const float ey = cy - h * 0.08f;
  for (int side = -1; side <= 1; side += 2) {
    const float ex = cx + side * w * 0.2f + gaze;
    if (mood == Mood::Sleepy) {
      // closed, curved like a resting smile
      draw_arc(layer, pt(ex, ey - ew * 0.35f), lroundf(ew * 0.6f), line, 25, 155, pal::COCOA, LV_OPA_COVER, true);
      continue;
    }
    const float eh = b->closed ? max(s * 0.03f, 2.0f) : open_h;
    draw_box(layer, area_at(ex, ey, ew, eh), LV_RADIUS_CIRCLE, pal::COCOA, LV_OPA_COVER, 0, 0);
    if (!b->closed) {
      draw_disc(layer, pt(ex + ew * 0.16f, ey - eh * 0.22f), max<int32_t>(1, lroundf(ew * 0.24f)), 0xFFFFFF, 235);
      if (big) draw_disc(layer, pt(ex - ew * 0.14f, ey + eh * 0.22f), lroundf(ew * 0.11f), 0xFFFFFF, 150);
    }
    if (mood == Mood::Worried) {
      // brows tilted up towards the middle
      const float y = ey - open_h * 0.78f;
      draw_line(layer, pt(ex - side * ew * 0.7f, y - s * 0.035f), pt(ex + side * ew * 0.6f, y), line, pal::COCOA,
                LV_OPA_COVER);
    }
  }

  // blush
  if (mood != Mood::Worried) {
    for (int side = -1; side <= 1; side += 2) {
      draw_box(layer, area_at(cx + side * w * 0.33f, cy + h * 0.1f, s * 0.14f, s * 0.08f), LV_RADIUS_CIRCLE,
               bpal::BLUSH, mood == Mood::Sleepy ? 90 : 150, 0, 0);
    }
  }

  // mouth
  const float m = cy + h * 0.2f;
  const int32_t mw = max<int32_t>(1, lroundf(s * 0.04f));
  switch (mood) {
    case Mood::Happy:
      draw_arc(layer, pt(cx, m - s * 0.07f), lroundf(s * 0.09f), mw, 30, 150, pal::COCOA, LV_OPA_COVER, true);
      break;
    case Mood::Excited: {
      const int32_t r = lroundf(s * 0.1f);
      draw_arc(layer, pt(cx, m - s * 0.035f), r, r, 0, 180, pal::COCOA, LV_OPA_COVER, false);
      if (big) draw_box(layer, area_at(cx, m + s * 0.03f, s * 0.1f, s * 0.045f), LV_RADIUS_CIRCLE, bpal::TONGUE,
                        LV_OPA_COVER, 0, 0);
      break;
    }
    case Mood::Worried: {
      lv_point_t prev = pt(cx - s * 0.08f, m);
      for (int i = 1; i <= 8; i++) {
        float f = i / 8.0f;
        lv_point_t p = pt(cx - s * 0.08f + f * s * 0.16f, m + sinf(f * 6.2832f) * s * 0.015f);
        draw_line(layer, prev, p, mw, pal::COCOA, LV_OPA_COVER);
        prev = p;
      }
      // a sweat drop slides down the temple
      const float k = fmodf(t / 1700.0f, 1.0f);
      const lv_point_t d = pt(head.x2 - w * 0.04f, head.y1 + h * (0.12f + 0.3f * k));
      const lv_opa_t o = (lv_opa_t)(220 * (1.0f - k));
      const int32_t dr = max<int32_t>(2, lroundf(s * 0.04f));
      draw_line(layer, {d.x, d.y - dr * 2}, d, max<int32_t>(1, dr / 2), bpal::DROP, o);
      draw_disc(layer, d, dr, bpal::DROP, o);
      break;
    }
    case Mood::Neutral:
      draw_line(layer, pt(cx - s * 0.07f, m), pt(cx + s * 0.07f, m), mw, pal::COCOA, LV_OPA_COVER);
      break;
    case Mood::Sleepy: {
      draw_arc(layer, pt(cx, m), max<int32_t>(2, lroundf(s * 0.03f)), mw, 0, 359, pal::COCOA, LV_OPA_COVER, false);
      // "z" letters float up and fade
      const lv_font_t* font = big ? &rb_font_16 : &rb_font_12;
      for (int i = 0; i < 2; i++) {
        const float k = fmodf(t / 2200.0f + i * 0.5f, 1.0f);
        lv_draw_label_dsc_t l;
        lv_draw_label_dsc_init(&l);
        l.font = font;
        l.color = C(bpal::SLATE);
        l.opa = (lv_opa_t)(230 * (k < 0.2f ? k / 0.2f : 1.0f - (k - 0.2f) / 0.8f));
        l.text = "z";
        const float zx = head.x2 - s * 0.16f + k * s * 0.1f;
        const float zy = head.y1 - s * 0.02f - k * s * 0.2f;
        lv_area_t za = {(int32_t)zx, (int32_t)zy - font->line_height, (int32_t)zx + font->line_height,
                        (int32_t)zy};
        lv_draw_label(layer, &l, &za);
      }
      break;
    }
  }
}

static void buddy_eyes(Buddy& b, bool closed) {
  b.closed = closed;
  if (b.face) lv_obj_invalidate(b.face);
}

// Animation callbacks: `v` is -100..100 for the gaze, pixels for the hop.
static void look_anim_cb(void* var, int32_t v) { ((Buddy*)var)->look = v; }

static void hop_anim_cb(void* var, int32_t v) {
  Buddy* b = (Buddy*)var;
  b->hop = v;
  lv_obj_set_style_translate_y(b->face, b->hop + b->breath, 0);
}

static void buddy_hop(Buddy& b, int height, int times) {
  lv_anim_t a;
  lv_anim_init(&a);
  lv_anim_set_var(&a, &b);
  lv_anim_set_exec_cb(&a, hop_anim_cb);
  lv_anim_set_values(&a, 0, -height);
  lv_anim_set_duration(&a, 200);
  lv_anim_set_playback_duration(&a, 220);
  lv_anim_set_repeat_count(&a, times);
  lv_anim_set_path_cb(&a, lv_anim_path_ease_out);
  lv_anim_start(&a);
  b.wiggle = 100;
}

static void buddy_set_mood(Buddy& b, Mood m) {
  if (b.mood != m && b.face) b.wiggle = max(b.wiggle, 70);  // a little "boing" when the mood changes
  b.mood = m;
  b.closed = false;
  if (b.face) lv_obj_invalidate(b.face);
}

// Tapping the buddy makes it happy for a moment.
static void buddy_poke(Buddy& b) {
  b.excited_until = lv_tick_get() + 1600;
  b.ping = 255;
  buddy_hop(b, max(3, b.size / 8), 1);
}

static void buddy_tick(Buddy& b, uint32_t dt) {
  if (!b.face) return;
  b.t += dt;
  if (b.wiggle > 0) b.wiggle = max(0, b.wiggle - 3);
  if (b.ping > 0) b.ping = max(0, b.ping - 12);
  if (b.excited_until && (int32_t)(b.excited_until - lv_tick_get()) <= 0) b.excited_until = 0;
  // breathing: slow and deep when asleep, light otherwise
  const bool asleep = buddy_shown_mood(b) == Mood::Sleepy;
  const float period = asleep ? 3600.0f : 2400.0f;
  const int breath = lroundf(sinf(b.t * 6.2832f / period) * (b.size >= 48 ? 2.0f : 1.0f));
  if (breath != b.breath) {
    b.breath = breath;
    lv_obj_set_style_translate_y(b.face, b.hop + b.breath, 0);
  }
  if (lv_screen_active() == b.screen) lv_obj_invalidate(b.face);
}

static void buddy_create(Buddy& b, lv_obj_t* parent, int size) {
  b.size = size;
  b.face = box(parent);
  b.screen = lv_obj_get_screen(parent);
  lv_obj_set_size(b.face, size, size);
  lv_obj_add_event_cb(b.face, buddy_draw_cb, LV_EVENT_DRAW_MAIN, &b);
  // The "z" and the glow reach a little past the box.
  lv_obj_add_event_cb(
      b.face, [](lv_event_t* e) { lv_event_set_ext_draw_size(e, 4); }, LV_EVENT_REFR_EXT_DRAW_SIZE, nullptr);
  lv_obj_refresh_ext_draw_size(b.face);
  static lv_timer_t* ticker = nullptr;
  if (!ticker) {
    ticker = lv_timer_create(
        [](lv_timer_t*) {
          buddy_tick(g_buddy, 40);
          buddy_tick(g_search_buddy, 40);
        },
        40, nullptr);
  }
}

static void blink_end_cb(lv_timer_t* t) {
  buddy_eyes(g_buddy, false);
  if (g_search_buddy.face) buddy_eyes(g_search_buddy, false);
  lv_timer_delete(t);
}

// ---------------------------------------------------------------- screens ---
struct Card {
  lv_obj_t* card;
  lv_obj_t* name_dot;
  lv_obj_t* name;
  lv_obj_t* plan;
  lv_obj_t* arc;
  lv_obj_t* pct;
  lv_obj_t* arc_caption;
  lv_obj_t* sec_label;
  lv_obj_t* sec_pct;
  lv_obj_t* sec_bar;
  lv_obj_t* reset;
  lv_obj_t* error;
};

static constexpr int HEADER_H = 44;
static constexpr int FOOTER_H = 32;
static constexpr int SWIPE_ZONE = 40;  // a swipe up that starts this close to the bottom opens Apps
static constexpr int SWIPE_DIST = 45;

static bool g_landscape = true;
static int g_w = 320, g_h = 240;

static lv_obj_t* g_home;
static lv_obj_t* g_body;
static lv_obj_t* g_waiting;
static lv_obj_t* g_wait_title;
static lv_obj_t* g_wait_body;
static lv_obj_t* g_mood_label;
static lv_obj_t* g_clock;
static lv_obj_t* g_link_dot;
static lv_obj_t* g_link_label;
static lv_obj_t* g_updated;
static Card g_cards[MAX_PROVIDERS];
static int g_card_count = 0;
static uint32_t g_built_layout = UINT32_MAX;
static LinkState g_link = LinkState::Waiting;

static lv_obj_t* g_detail = nullptr;
static int g_detail_index = -1;
static lv_timer_t* g_detail_timeout = nullptr;

static lv_obj_t* g_cost_btn;
static lv_obj_t* g_costs = nullptr;
static lv_timer_t* g_costs_timeout = nullptr;

static lv_obj_t* g_search;
static lv_obj_t* g_search_holder;
static lv_obj_t* g_search_title;
static lv_obj_t* g_search_body;
static lv_obj_t* g_search_help;
static lv_obj_t* g_setup;
static bool g_paired = false;
static bool g_setup_seen = false;  // the user pressed OK on the setup screen
static bool g_found = false;       // "Found you!" played; home is (about to be) shown

static void open_detail(int index);
static void close_detail();
static void open_costs();

static void card_clicked_cb(lv_event_t* e) {
  open_detail((int)(intptr_t)lv_event_get_user_data(e));
}

static void refresh_clicked_cb(lv_event_t*) {
  if (ui_on_refresh_request) ui_on_refresh_request();
  lv_label_set_text(g_updated, "...");
}

static void build_card(Card& c, lv_obj_t* parent, int index, int count) {
  c.card = lv_obj_create(parent);
  lv_obj_remove_style_all(c.card);
  lv_obj_add_flag(c.card, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_remove_flag(c.card, LV_OBJ_FLAG_SCROLLABLE);
  lv_obj_set_style_bg_opa(c.card, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(c.card, C(pal::CARD), 0);
  lv_obj_set_style_bg_color(c.card, C(0x30271F), LV_STATE_PRESSED);
  lv_obj_set_style_border_width(c.card, 1, 0);
  lv_obj_set_style_border_color(c.card, C(pal::CARD_EDGE), 0);
  lv_obj_set_style_radius(c.card, 14, 0);
  lv_obj_set_style_pad_all(c.card, 8, 0);
  lv_obj_add_event_cb(c.card, card_clicked_cb, LV_EVENT_CLICKED, (void*)(intptr_t)index);

  int arc_size;
  lv_obj_t* text_col;
  if (g_landscape) {
    int visible = count < 2 ? count : 2;
    int w = (g_w - 8 * (visible + 1)) / (visible ? visible : 1);
    lv_obj_set_size(c.card, w, LV_PCT(100));
    lv_obj_set_flex_flow(c.card, LV_FLEX_FLOW_COLUMN);
    lv_obj_set_flex_align(c.card, LV_FLEX_ALIGN_SPACE_BETWEEN, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
    arc_size = 76;
    text_col = c.card;
  } else {
    int visible = count < 2 ? 1 : 2;
    int h = (g_h - HEADER_H - FOOTER_H - 8 * (visible + 1)) / visible;
    lv_obj_set_size(c.card, LV_PCT(100), h);
    lv_obj_set_flex_flow(c.card, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(c.card, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(c.card, 10, 0);
    arc_size = 84;
  }

  // name row
  lv_obj_t* top = box(c.card);
  lv_obj_set_size(top, LV_PCT(100), LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(top, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(top, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(top, 6, 0);
  c.name_dot = make_mark(top, 18);
  c.name = label(top, &rb_font_16, pal::TEXT);
  // Fixed base width + grow: takes the remaining space and never wraps.
  lv_obj_set_size(c.name, 10, 20);
  lv_obj_set_flex_grow(c.name, 1);
  lv_label_set_long_mode(c.name, LV_LABEL_LONG_DOT);
  c.plan = label(top, &rb_font_12, pal::MUTED);

  // gauge
  lv_obj_t* gauge = box(c.card);
  lv_obj_set_size(gauge, arc_size, arc_size);
  c.arc = make_gauge(gauge, arc_size);
  lv_obj_center(c.arc);
  c.pct = label(gauge, &rb_font_20, pal::TEXT, "--");
  lv_obj_align(c.pct, LV_ALIGN_CENTER, 0, -4);
  c.arc_caption = label(gauge, &rb_font_12, pal::MUTED);
  lv_obj_set_style_text_align(c.arc_caption, LV_TEXT_ALIGN_CENTER, 0);
  lv_obj_set_style_text_line_space(c.arc_caption, -2, 0);
  lv_obj_align(c.arc_caption, LV_ALIGN_CENTER, 0, 16);

  if (!g_landscape) {
    // Portrait: gauge on the left, name and details stacked on the right.
    text_col = box(c.card);
    lv_obj_set_flex_grow(text_col, 1);
    lv_obj_set_height(text_col, LV_PCT(100));
    lv_obj_set_flex_flow(text_col, LV_FLEX_FLOW_COLUMN);
    lv_obj_set_flex_align(text_col, LV_FLEX_ALIGN_SPACE_EVENLY, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_START);
    lv_obj_set_parent(top, text_col);
    // Narrow column: the plan gets its own line under the name.
    lv_obj_set_parent(c.plan, text_col);
    lv_obj_move_to_index(gauge, 0);
  }

  lv_obj_t* sec = box(text_col);
  lv_obj_set_size(sec, LV_PCT(100), LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(sec, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(sec, LV_FLEX_ALIGN_SPACE_BETWEEN, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  c.sec_label = label(sec, &rb_font_12, pal::MUTED);
  c.sec_pct = label(sec, &rb_font_12, pal::TEXT);
  c.sec_bar = make_bar(text_col, 6);

  c.reset = label(text_col, &rb_font_12, pal::MUTED);
  c.error = label(text_col, &rb_font_12, pal::RED);
  lv_obj_set_width(c.error, LV_PCT(100));
  lv_label_set_long_mode(c.error, LV_LABEL_LONG_DOT);
  lv_obj_add_flag(c.error, LV_OBJ_FLAG_HIDDEN);
}

static void update_card(Card& c, const Provider& p) {
  uint32_t accent = p.color ? p.color : pal::MUTED;
  mark_set(c.name_dot, p.id, accent, p.ok);
  lv_label_set_text(c.name, p.name);
  lv_label_set_text(c.plan, p.plan);

  const UsageWindow* prim = p.window_count > 0 ? &p.windows[0] : nullptr;
  const UsageWindow* sec = p.window_count > 1 ? &p.windows[1] : nullptr;

  if (prim && prim->used >= 0) {
    gauge_set(c.arc, prim->used);
    lv_label_set_text_fmt(c.pct, "%d%%", shown_value(prim->used));
    // "left" goes on a second line, down in the gauge's open end, so the
    // caption never runs into the ring.
    if (g_state.show_left) {
      lv_label_set_text_fmt(c.arc_caption, "%s\n%s", prim->label, tr(S_LEFT));
      lv_obj_align(c.arc_caption, LV_ALIGN_CENTER, 0, 22);
    } else {
      lv_label_set_text(c.arc_caption, prim->label);
      lv_obj_align(c.arc_caption, LV_ALIGN_CENTER, 0, 16);
    }
  } else {
    gauge_set(c.arc, -1);
    lv_label_set_text(c.pct, "--");
    lv_label_set_text(c.arc_caption, prim ? prim->label : "");
  }

  if (sec && sec->used >= 0) {
    if (g_state.show_left) {
      lv_label_set_text_fmt(c.sec_label, "%s %s", sec->label, tr(S_LEFT));
    } else {
      lv_label_set_text(c.sec_label, sec->label);
    }
    lv_label_set_text_fmt(c.sec_pct, "%d%%", shown_value(sec->used));
    lv_bar_set_value(c.sec_bar, shown_value(sec->used), LV_ANIM_ON);
    lv_obj_set_style_bg_color(c.sec_bar, C(level_color(sec->used)), LV_PART_INDICATOR);
    lv_obj_remove_flag(lv_obj_get_parent(c.sec_label), LV_OBJ_FLAG_HIDDEN);
    lv_obj_remove_flag(c.sec_bar, LV_OBJ_FLAG_HIDDEN);
  } else {
    lv_obj_add_flag(lv_obj_get_parent(c.sec_label), LV_OBJ_FLAG_HIDDEN);
    lv_obj_add_flag(c.sec_bar, LV_OBJ_FLAG_HIDDEN);
  }

  if (!p.ok && p.error[0]) {
    lv_label_set_text(c.error, p.error);
    lv_obj_remove_flag(c.error, LV_OBJ_FLAG_HIDDEN);
    lv_obj_add_flag(c.reset, LV_OBJ_FLAG_HIDDEN);
  } else {
    lv_obj_add_flag(c.error, LV_OBJ_FLAG_HIDDEN);
    lv_obj_remove_flag(c.reset, LV_OBJ_FLAG_HIDDEN);
  }
}

static void tick_card(Card& c, const Provider& p) {
  char buf[40];
  if (p.window_count > 0) {
    fmt_reset(p.windows[0], buf, sizeof buf);
    lv_label_set_text(c.reset, buf);
  } else {
    lv_label_set_text(c.reset, tr(S_NO_LIMITS));
  }
}

static void rebuild_cards() {
  lv_obj_clean(g_body);
  g_card_count = g_state.provider_count;
  for (int i = 0; i < g_card_count; i++) build_card(g_cards[i], g_body, i, g_card_count);
  g_built_layout = g_state.layout_rev;
}

// Highest use of the 5-hour and weekly windows across all tools, 0..100.
static int worst_used() {
  int worst = 0;
  for (int i = 0; i < g_state.provider_count; i++) {
    const Provider& p = g_state.providers[i];
    for (int w = 0; w < p.window_count && w < 2; w++) worst = max(worst, p.windows[w].used);
  }
  return worst;
}

static Mood current_mood() {
  if (g_link != LinkState::Connected || !g_state.have_data) return Mood::Sleepy;
  int worst = 0;
  for (int i = 0; i < g_state.provider_count; i++) {
    const Provider& p = g_state.providers[i];
    for (int w = 0; w < p.window_count && w < 2; w++) worst = max(worst, p.windows[w].used);
  }
  if (worst >= 100) return Mood::Worried;
  if (worst >= 85) return Mood::Worried;
  if (worst >= 60) return Mood::Neutral;
  return Mood::Happy;
}

static const char* mood_text(Mood m) {
  if (g_link != LinkState::Connected) return tr(g_link == LinkState::Waiting ? S_MOOD_WAIT : S_MOOD_SLEEP);
  int worst = 0;
  for (int i = 0; i < g_state.provider_count; i++) {
    const Provider& p = g_state.providers[i];
    if (p.window_count > 0) worst = max(worst, p.windows[0].used);
  }
  switch (m) {
    case Mood::Happy: return tr(S_MOOD_CHILL);
    case Mood::Neutral: return tr(S_MOOD_GOOD);
    case Mood::Worried: return worst >= 100 ? tr(S_MOOD_MAXED) : tr(S_MOOD_SLOW);
    default: return tr(S_MOOD_SLEEP);
  }
}

static void refresh_mood() {
  Mood m = current_mood();
  if (m != g_buddy.mood) buddy_set_mood(g_buddy, m);
  lv_label_set_text(g_mood_label, mood_text(m));
}

static void build_home() {
  g_home = lv_obj_create(nullptr);
  lv_obj_remove_style_all(g_home);
  lv_obj_set_style_bg_opa(g_home, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(g_home, C(pal::BG), 0);
  lv_obj_set_flex_flow(g_home, LV_FLEX_FLOW_COLUMN);
  lv_obj_remove_flag(g_home, LV_OBJ_FLAG_SCROLLABLE);

  // header
  lv_obj_t* header = box(g_home);
  lv_obj_set_size(header, LV_PCT(100), 44);
  lv_obj_set_style_pad_hor(header, 10, 0);
  lv_obj_set_flex_flow(header, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(header, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(header, 8, 0);
  buddy_create(g_buddy, header, 32);
  lv_obj_add_flag(g_buddy.face, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_ext_click_area(g_buddy.face, 6);
  lv_obj_add_event_cb(g_buddy.face, [](lv_event_t*) { buddy_poke(g_buddy); }, LV_EVENT_CLICKED, nullptr);
  lv_obj_t* titles = box(header);
  lv_obj_set_flex_grow(titles, 1);
  lv_obj_set_height(titles, LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(titles, LV_FLEX_FLOW_COLUMN);
  label(titles, &rb_font_14, pal::TEXT, tr(S_TITLE));
  g_mood_label = label(titles, &rb_font_12, pal::MUTED);
  g_clock = label(header, &rb_font_20, pal::TEXT, "--:--");

  // body
  g_body = box(g_home);
  lv_obj_set_width(g_body, LV_PCT(100));
  lv_obj_set_flex_grow(g_body, 1);
  lv_obj_set_style_pad_all(g_body, 8, 0);
  lv_obj_set_style_pad_gap(g_body, 8, 0);
  // Clickable so drags in the gaps between cards scroll too.
  lv_obj_add_flag(g_body, LV_OBJ_FLAG_SCROLLABLE);
  lv_obj_add_flag(g_body, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_scrollbar_mode(g_body, LV_SCROLLBAR_MODE_OFF);
  if (g_landscape) {
    lv_obj_set_flex_flow(g_body, LV_FLEX_FLOW_ROW);
    lv_obj_set_scroll_dir(g_body, LV_DIR_HOR);
    lv_obj_set_scroll_snap_x(g_body, LV_SCROLL_SNAP_START);
  } else {
    lv_obj_set_flex_flow(g_body, LV_FLEX_FLOW_COLUMN);
    lv_obj_set_scroll_dir(g_body, LV_DIR_VER);
    lv_obj_set_scroll_snap_y(g_body, LV_SCROLL_SNAP_START);
  }

  // waiting panel (overlays the body until the first state arrives)
  g_waiting = box(g_home);
  lv_obj_add_flag(g_waiting, LV_OBJ_FLAG_FLOATING);
  lv_obj_set_size(g_waiting, LV_PCT(100), g_h - HEADER_H - FOOTER_H);
  lv_obj_set_pos(g_waiting, 0, 44);
  lv_obj_set_flex_flow(g_waiting, LV_FLEX_FLOW_COLUMN);
  lv_obj_set_flex_align(g_waiting, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_row(g_waiting, 6, 0);
  g_wait_title = label(g_waiting, &rb_font_28, pal::PEACH, tr(S_WAIT_TITLE));
  g_wait_body = label(g_waiting, &rb_font_14, pal::MUTED, tr(S_WAIT_BODY));
  lv_obj_set_style_text_align(g_wait_body, LV_TEXT_ALIGN_CENTER, 0);

  // footer
  lv_obj_t* footer = box(g_home);
  lv_obj_set_size(footer, LV_PCT(100), FOOTER_H);
  lv_obj_set_style_pad_hor(footer, 10, 0);
  lv_obj_set_flex_flow(footer, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(footer, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(footer, 6, 0);
  g_link_dot = dot(footer, 7, pal::FAINT);
  g_link_label = label(footer, &rb_font_12, pal::MUTED, tr(S_LINK_WAIT));
  g_updated = label(footer, &rb_font_12, pal::FAINT);
  lv_obj_set_flex_grow(g_updated, 1);
  lv_obj_set_style_text_align(g_updated, LV_TEXT_ALIGN_RIGHT, 0);
  lv_label_set_long_mode(g_updated, LV_LABEL_LONG_DOT);

  g_cost_btn = icon_button(footer, 38, 28, &rb_font_16, pal::PEACH, "$",
                           [](lv_event_t*) { open_costs(); });
  lv_obj_add_flag(g_cost_btn, LV_OBJ_FLAG_HIDDEN);
  icon_button(footer, 38, 28, &rb_font_14, pal::MUTED, LV_SYMBOL_REFRESH, refresh_clicked_cb);

  // Handle at the bottom edge: swipe up for the app launcher.
  lv_obj_t* handle = box(g_home);
  lv_obj_add_flag(handle, LV_OBJ_FLAG_FLOATING);
  lv_obj_set_size(handle, 40, 3);
  lv_obj_set_style_radius(handle, 2, 0);
  lv_obj_set_style_bg_opa(handle, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(handle, C(pal::FAINT), 0);
  lv_obj_align(handle, LV_ALIGN_BOTTOM_MID, 0, -2);
}

// ----------------------------------------------------------------- detail ---
static void back_clicked_cb(lv_event_t*) { close_detail(); }

static void detail_timeout_cb(lv_timer_t*) { close_detail(); }

static void build_detail(int index) {
  const Provider& p = g_state.providers[index];
  uint32_t accent = p.color ? p.color : pal::MUTED;

  lv_obj_t* scr = lv_obj_create(nullptr);
  lv_obj_remove_style_all(scr);
  lv_obj_set_style_bg_opa(scr, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(scr, C(pal::BG), 0);
  lv_obj_set_flex_flow(scr, LV_FLEX_FLOW_COLUMN);
  lv_obj_remove_flag(scr, LV_OBJ_FLAG_SCROLLABLE);
  // Tapping anywhere outside the list also goes back.
  lv_obj_add_flag(scr, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_add_event_cb(scr, back_clicked_cb, LV_EVENT_CLICKED, nullptr);

  lv_obj_t* header = box(scr);
  lv_obj_set_size(header, LV_PCT(100), 44);
  lv_obj_set_style_pad_hor(header, 8, 0);
  lv_obj_set_flex_flow(header, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(header, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(header, 8, 0);

  icon_button(header, 40, 32, &rb_font_16, pal::TEXT, LV_SYMBOL_LEFT, back_clicked_cb);

  mark(header, 20, p.id, accent, p.ok);
  lv_obj_t* name = label(header, &rb_font_20, pal::TEXT, p.name);
  lv_obj_set_flex_grow(name, 1);
  label(header, &rb_font_12, pal::MUTED, p.plan);

  lv_obj_t* list = box(scr);
  // Clickable so it can be dragged; taps on it do not leave the page.
  lv_obj_add_flag(list, LV_OBJ_FLAG_SCROLLABLE);
  lv_obj_add_flag(list, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_scrollbar_mode(list, LV_SCROLLBAR_MODE_ACTIVE);
  lv_obj_set_width(list, LV_PCT(100));
  lv_obj_set_flex_grow(list, 1);
  lv_obj_set_style_pad_hor(list, 12, 0);
  lv_obj_set_style_pad_bottom(list, 10, 0);
  lv_obj_set_style_pad_row(list, 10, 0);
  lv_obj_set_flex_flow(list, LV_FLEX_FLOW_COLUMN);

  char buf[64];
  for (int i = 0; i < p.window_count; i++) {
    const UsageWindow& w = p.windows[i];
    lv_obj_t* row = box(list);
    lv_obj_set_size(row, LV_PCT(100), LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(row, LV_FLEX_FLOW_ROW_WRAP);
    lv_obj_set_flex_align(row, LV_FLEX_ALIGN_SPACE_BETWEEN, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_row(row, 4, 0);
    label(row, &rb_font_14, pal::TEXT, w.label);
    if (w.used >= 0 && g_state.show_left) {
      snprintf(buf, sizeof buf, "%d%% %s", shown_value(w.used), tr(S_LEFT));
    } else if (w.used >= 0) {
      snprintf(buf, sizeof buf, "%d%%", w.used);
    } else {
      snprintf(buf, sizeof buf, "--");
    }
    label(row, &rb_font_14, w.used >= LEVEL_WARN ? level_color(w.used) : w.used >= 0 ? pal::TEXT : pal::MUTED, buf);
    lv_obj_t* bar = make_bar(row, 8);
    lv_bar_set_value(bar, max(0, shown_value(w.used)), LV_ANIM_OFF);
    lv_obj_set_style_bg_color(bar, C(level_color(w.used)), LV_PART_INDICATOR);
    fmt_reset(w, buf, sizeof buf);
    if (buf[0]) {
      char at[16];
      fmt_clock(w.reset, at, sizeof at);
      char line[80];
      int64_t left = w.reset - now_unix();
      if (left > 86400) {
        snprintf(line, sizeof line, "%s", buf);
      } else {
        snprintf(line, sizeof line, "%s  (%s)", buf, at);
      }
      label(row, &rb_font_12, pal::MUTED, line);
    }
  }
  if (p.window_count == 0) label(list, &rb_font_14, pal::MUTED, tr(S_NO_LIMITS));
  if (!p.ok && p.error[0]) {
    lv_obj_t* err = label(list, &rb_font_12, pal::RED, p.error);
    lv_obj_set_width(err, LV_PCT(100));
    lv_label_set_long_mode(err, LV_LABEL_LONG_WRAP);
  }
  if (p.account[0]) {
    snprintf(buf, sizeof buf, "%s: %s", tr(S_ACCOUNT), p.account);
    lv_obj_t* acc = label(list, &rb_font_12, pal::FAINT, buf);
    lv_obj_set_width(acc, LV_PCT(100));
    lv_label_set_long_mode(acc, LV_LABEL_LONG_DOT);
  }
  if (p.cost30 >= 0) {
    char money[16];
    fmt_money(p.cost30, money, sizeof money);
    snprintf(buf, sizeof buf, "%s: %s", tr(S_COST_30), money);
    label(list, &rb_font_12, pal::MUTED, buf);
  }
  fmt_ago(p.updated, buf, sizeof buf);
  if (buf[0]) label(list, &rb_font_12, pal::FAINT, buf);

  lv_obj_t* old = g_detail;
  g_detail = scr;
  g_detail_index = index;
  lv_screen_load_anim(scr, old ? LV_SCR_LOAD_ANIM_NONE : LV_SCR_LOAD_ANIM_MOVE_LEFT, old ? 0 : 180, 0, false);
  if (old) lv_obj_delete_delayed(old, 100);
}

static void open_detail(int index) {
  if (index < 0 || index >= g_state.provider_count) return;
  build_detail(index);
  if (g_detail_timeout) lv_timer_delete(g_detail_timeout);
  g_detail_timeout = lv_timer_create(detail_timeout_cb, 45000, nullptr);
  lv_timer_set_repeat_count(g_detail_timeout, 1);
  lv_timer_set_auto_delete(g_detail_timeout, false);
}

static void close_detail() {
  if (!g_detail) return;
  if (g_detail_timeout) {
    lv_timer_delete(g_detail_timeout);
    g_detail_timeout = nullptr;
  }
  lv_obj_t* old = g_detail;
  g_detail = nullptr;
  g_detail_index = -1;
  lv_screen_load_anim(g_home, LV_SCR_LOAD_ANIM_MOVE_RIGHT, 180, 0, false);
  // Delete after the animation finished.
  lv_obj_delete_delayed(old, 250);
}


// ------------------------------------------------------------------ costs ---
static lv_obj_t* plain_screen() {
  lv_obj_t* scr = lv_obj_create(nullptr);
  lv_obj_remove_style_all(scr);
  lv_obj_set_style_bg_opa(scr, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(scr, C(pal::BG), 0);
  lv_obj_remove_flag(scr, LV_OBJ_FLAG_SCROLLABLE);
  return scr;
}

static lv_obj_t* text_button(lv_obj_t* parent, const char* text, bool primary, lv_event_cb_t cb) {
  lv_obj_t* b = lv_obj_create(parent);
  lv_obj_remove_style_all(b);
  lv_obj_set_size(b, LV_SIZE_CONTENT, 38);
  lv_obj_set_style_pad_hor(b, 20, 0);
  lv_obj_set_style_radius(b, BTN_RADIUS, 0);
  lv_obj_set_style_bg_opa(b, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(b, C(primary ? 0x8A5A40 : pal::CARD), 0);
  lv_obj_set_style_bg_color(b, C(primary ? 0xA06A4C : pal::CARD_EDGE), LV_STATE_PRESSED);
  lv_obj_set_style_border_width(b, primary ? 0 : 1, 0);
  lv_obj_set_style_border_color(b, C(pal::CARD_EDGE), 0);
  lv_obj_set_ext_click_area(b, 6);
  lv_obj_add_event_cb(b, cb, LV_EVENT_CLICKED, nullptr);
  lv_obj_t* l = label(b, &rb_font_14, primary ? pal::TEXT : pal::MUTED, text);
  lv_obj_center(l);
  return b;
}

static void close_costs() {
  if (!g_costs) return;
  if (g_costs_timeout) {
    lv_timer_delete(g_costs_timeout);
    g_costs_timeout = nullptr;
  }
  lv_obj_t* old = g_costs;
  g_costs = nullptr;
  lv_screen_load_anim(g_home, LV_SCR_LOAD_ANIM_MOVE_BOTTOM, 180, 0, false);
  lv_obj_delete_delayed(old, 250);
}

// Hand-drawn look: one stacked bar per day, each tool's part hatched in its colour with a
// bright top edge; today stands out, the busiest day and today carry their amount, and a
// dashed line marks the daily average.
static void hatch(lv_layer_t* layer, const lv_area_t& a, uint32_t color, lv_opa_t opa) {
  const lv_area_t saved = layer->_clip_area;
  lv_area_t clip = {max(a.x1, saved.x1), max(a.y1, saved.y1), min(a.x2, saved.x2), min(a.y2, saved.y2)};
  if (clip.x1 > clip.x2 || clip.y1 > clip.y2) return;
  layer->_clip_area = clip;
  lv_draw_line_dsc_t ln;
  lv_draw_line_dsc_init(&ln);
  ln.color = C(color);
  ln.opa = opa;
  ln.width = 1;
  int32_t h = lv_area_get_height(&a);
  for (int32_t x = a.x1 - h; x <= a.x2; x += 5) {
    ln.p1.x = x;
    ln.p1.y = a.y2 + 1;
    ln.p2.x = x + h + 1;
    ln.p2.y = a.y1;
    lv_draw_line(layer, &ln);
  }
  layer->_clip_area = saved;
}

// Small text centred on cx (kept inside `bounds`), optionally on a pill so lines stay readable.
static void chart_text(lv_layer_t* layer, const lv_area_t& bounds, int32_t cx, int32_t bottom, const char* text,
                       uint32_t color, bool pill) {
  lv_point_t size;
  lv_text_get_size(&size, text, &rb_font_12, 0, 0, LV_COORD_MAX, LV_TEXT_FLAG_NONE);
  const int32_t pad = pill ? 4 : 0;
  int32_t x1 = cx - size.x / 2 - pad;
  x1 = max(bounds.x1, min(x1, bounds.x2 - size.x - 2 * pad));
  lv_area_t a = {x1 + pad, bottom - size.y, x1 + pad + size.x - 1, bottom - 1};
  if (pill) {
    lv_draw_rect_dsc_t r;
    lv_draw_rect_dsc_init(&r);
    r.bg_color = C(pal::BG);
    r.border_color = C(pal::CARD_EDGE);
    r.border_width = 1;
    r.radius = 4;
    lv_area_t p = {a.x1 - pad, a.y1 - 1, a.x2 + pad, a.y2 + 1};
    lv_draw_rect(layer, &r, &p);
  }
  lv_draw_label_dsc_t d;
  lv_draw_label_dsc_init(&d);
  d.font = &rb_font_12;
  d.color = C(color);
  d.text = text;
  d.text_local = 1;
  lv_draw_label(layer, &d, &a);
}

static void cost_chart_draw_cb(lv_event_t* e) {
  const CostData& c = g_state.cost;
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t box_a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &box_a);

  int32_t total[COST_DAYS] = {};
  int32_t max_v = 0, sum = 0, max_d = COST_DAYS - 1;
  for (int d = 0; d < COST_DAYS; d++) {
    for (int s = 0; s < c.series_count; s++) total[d] += max<int32_t>(0, c.series[s].days[d]);
    sum += total[d];
    if (total[d] > max_v) {
      max_v = total[d];
      max_d = d;
    }
  }
  const int32_t top = box_a.y1 + 16;  // room for the amount over the tallest bar
  const int32_t base = box_a.y2 - 1;
  const int32_t span = max<int32_t>(1, base - top);
  const int32_t slot = lv_area_get_width(&box_a) / COST_DAYS;
  const int32_t gap = max<int32_t>(3, slot / 4);
  const int32_t x0 = box_a.x1 + (lv_area_get_width(&box_a) - slot * COST_DAYS) / 2;
  auto y_of = [&](int32_t v) { return base - (int32_t)((int64_t)v * span / max<int32_t>(1, max_v)); };

  // baseline
  lv_draw_line_dsc_t ln;
  lv_draw_line_dsc_init(&ln);
  ln.color = C(pal::CARD_EDGE);
  ln.width = 1;
  ln.p1.x = box_a.x1;
  ln.p1.y = base + 1;
  ln.p2.x = box_a.x2;
  ln.p2.y = base + 1;
  lv_draw_line(layer, &ln);

  lv_draw_rect_dsc_t r;
  for (int d = 0; d < COST_DAYS; d++) {
    const bool today = d == COST_DAYS - 1;
    const int32_t x1 = x0 + d * slot + gap / 2;
    const int32_t x2 = x1 + slot - gap - 1;
    if (total[d] <= 0) {
      // empty day: a faint stub keeps the rhythm of the row
      lv_draw_rect_dsc_init(&r);
      r.bg_color = C(pal::TRACK);
      r.radius = 1;
      lv_area_t a = {x1, base - 2, x2, base};
      lv_draw_rect(layer, &r, &a);
      continue;
    }
    int32_t acc = 0;
    int32_t bar_top = base;
    uint32_t cap_color = pal::MUTED;  // colour of the tool with the largest share
    int32_t cap_v = 0;
    for (int s = 0; s < c.series_count; s++) {
      int32_t v = max<int32_t>(0, c.series[s].days[d]);
      if (v <= 0) continue;
      int32_t y2 = y_of(acc);
      acc += v;
      int32_t y1 = min(y_of(acc), y2 - 1);
      lv_area_t a = {x1, y1, x2, y2};
      lv_draw_rect_dsc_init(&r);
      r.bg_color = C(c.series[s].color);
      r.bg_opa = today ? LV_OPA_40 : LV_OPA_20;
      r.border_color = C(c.series[s].color);
      r.border_opa = today ? LV_OPA_COVER : LV_OPA_60;
      r.border_width = 1;
      r.radius = 2;
      lv_draw_rect(layer, &r, &a);
      hatch(layer, a, c.series[s].color, today ? LV_OPA_80 : LV_OPA_50);
      bar_top = y1;
      if (v > cap_v) {
        cap_v = v;
        cap_color = c.series[s].color;
      }
    }
    // bright cap, like a pencil stroke along the top
    lv_draw_rect_dsc_init(&r);
    r.bg_color = lv_color_lighten(C(cap_color), LV_OPA_50);
    r.radius = 1;
    lv_area_t cap = {x1, bar_top, x2, bar_top + 1};
    lv_draw_rect(layer, &r, &cap);

    if (d == max_d || today) {
      char money[16];
      fmt_money(total[d], money, sizeof money);
      chart_text(layer, box_a, (x1 + x2) / 2, bar_top - 2, money, today ? pal::AMBER : pal::TEXT, false);
    }
  }

  // daily average
  if (sum > 0) {
    int32_t avg = sum / COST_DAYS;
    int32_t y = y_of(avg);
    ln.color = C(pal::MUTED);
    ln.opa = LV_OPA_70;
    ln.dash_width = 4;
    ln.dash_gap = 3;
    ln.p1.x = box_a.x1;
    ln.p1.y = y;
    ln.p2.x = box_a.x2;
    ln.p2.y = y;
    lv_draw_line(layer, &ln);
    char money[16], line[32];
    fmt_money(avg, money, sizeof money);
    snprintf(line, sizeof line, tr(S_AVG_DAY), money);
    chart_text(layer, box_a, box_a.x1, y - 3, line, pal::MUTED, true);
  }
}

static void build_costs() {
  const CostData& c = g_state.cost;
  lv_obj_t* scr = plain_screen();
  lv_obj_set_flex_flow(scr, LV_FLEX_FLOW_COLUMN);
  lv_obj_add_flag(scr, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_add_event_cb(scr, [](lv_event_t*) { close_costs(); }, LV_EVENT_CLICKED, nullptr);

  lv_obj_t* header = box(scr);
  lv_obj_set_size(header, LV_PCT(100), 40);
  lv_obj_set_style_pad_hor(header, 8, 0);
  lv_obj_set_flex_flow(header, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(header, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(header, 8, 0);
  icon_button(header, 40, 32, &rb_font_16, pal::TEXT, LV_SYMBOL_LEFT,
              [](lv_event_t*) { close_costs(); });
  lv_obj_t* title = label(header, &rb_font_20, pal::TEXT, tr(S_COSTS));
  lv_obj_set_flex_grow(title, 1);
  label(header, &rb_font_12, pal::MUTED, tr(S_API_VALUE));

  // headline numbers
  lv_obj_t* tiles = box(scr);
  lv_obj_set_size(tiles, LV_PCT(100), LV_SIZE_CONTENT);
  lv_obj_set_style_pad_hor(tiles, 8, 0);
  lv_obj_set_style_pad_column(tiles, 6, 0);
  lv_obj_set_flex_flow(tiles, LV_FLEX_FLOW_ROW);
  const struct {
    Str caption;
    int32_t cents;
  } tile_data[3] = {{S_TODAY, c.today}, {S_7D, c.week}, {S_30D, c.month}};
  char money[16];
  for (const auto& t : tile_data) {
    lv_obj_t* tile = box(tiles);
    lv_obj_set_flex_grow(tile, 1);
    lv_obj_set_height(tile, LV_SIZE_CONTENT);
    lv_obj_set_style_bg_opa(tile, LV_OPA_COVER, 0);
    lv_obj_set_style_bg_color(tile, C(pal::CARD), 0);
    lv_obj_set_style_radius(tile, 10, 0);
    lv_obj_set_style_pad_all(tile, 6, 0);
    lv_obj_set_flex_flow(tile, LV_FLEX_FLOW_COLUMN);
    label(tile, &rb_font_12, pal::MUTED, tr(t.caption));
    fmt_money(t.cents, money, sizeof money);
    label(tile, g_landscape ? &rb_font_16 : &rb_font_14, pal::TEXT, money);
  }

  // daily bars, one colour per tool
  lv_obj_t* area = box(scr);
  lv_obj_set_width(area, LV_PCT(100));
  lv_obj_set_flex_grow(area, 1);
  lv_obj_set_style_pad_hor(area, 10, 0);
  lv_obj_set_style_pad_top(area, 8, 0);
  lv_obj_set_flex_flow(area, LV_FLEX_FLOW_COLUMN);

  lv_obj_t* ch = box(area);
  lv_obj_set_width(ch, LV_PCT(100));
  lv_obj_set_flex_grow(ch, 1);
  lv_obj_add_event_cb(ch, cost_chart_draw_cb, LV_EVENT_DRAW_MAIN, nullptr);

  lv_obj_t* xrow = box(area);
  lv_obj_set_size(xrow, LV_PCT(100), LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(xrow, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(xrow, LV_FLEX_ALIGN_SPACE_BETWEEN, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  for (int i = 0; i < 3; i++) label(xrow, &rb_font_12, pal::MUTED, c.x_labels[i]);

  // legend: identity never by colour alone
  lv_obj_t* legend = box(scr);
  lv_obj_set_size(legend, LV_PCT(100), 26);
  lv_obj_set_style_pad_hor(legend, 10, 0);
  lv_obj_set_style_pad_column(legend, 6, 0);
  lv_obj_set_flex_flow(legend, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(legend, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  char line[48];
  for (int s = 0; s < c.series_count; s++) {
    mark(legend, 12, c.series[s].name, c.series[s].color);
    fmt_money(c.series[s].month, money, sizeof money);
    snprintf(line, sizeof line, "%s %s%s", c.series[s].name, money, s + 1 < c.series_count ? "   " : "");
    label(legend, &rb_font_12, pal::TEXT, line);
  }

  lv_obj_t* old = g_costs;
  g_costs = scr;
  lv_screen_load_anim(scr, old ? LV_SCR_LOAD_ANIM_NONE : LV_SCR_LOAD_ANIM_MOVE_TOP, old ? 0 : 180, 0, false);
  if (old) lv_obj_delete_delayed(old, 100);
}

static void open_costs() {
  if (!g_state.cost.valid) return;
  build_costs();
  if (g_costs_timeout) lv_timer_delete(g_costs_timeout);
  g_costs_timeout = lv_timer_create([](lv_timer_t*) { close_costs(); }, 45000, nullptr);
  lv_timer_set_repeat_count(g_costs_timeout, 1);
  lv_timer_set_auto_delete(g_costs_timeout, false);
}

// -------------------------------------------------------------- launcher ---
static lv_obj_t* g_launcher = nullptr;
static lv_obj_t* g_launcher_clock = nullptr;
static lv_timer_t* g_launcher_timeout = nullptr;

static void close_launcher() {
  if (!g_launcher || lv_screen_active() != g_launcher) return;
  if (g_launcher_timeout) lv_timer_pause(g_launcher_timeout);
  lv_screen_load_anim(g_home, LV_SCR_LOAD_ANIM_MOVE_BOTTOM, 200, 0, false);
}

// Empty slot for a future app: a dashed outline, sketched rather than boxed.
static void slot_draw_cb(lv_event_t* e) {
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  lv_draw_line_dsc_t l;
  lv_draw_line_dsc_init(&l);
  l.color = C(pal::CARD_EDGE);
  l.width = 1;
  l.dash_width = 5;
  l.dash_gap = 4;
  const int32_t k = 8;  // open corners
  const int32_t seg[4][4] = {{a.x1 + k, a.y1, a.x2 - k, a.y1},
                             {a.x1 + k, a.y2, a.x2 - k, a.y2},
                             {a.x1, a.y1 + k, a.x1, a.y2 - k},
                             {a.x2, a.y1 + k, a.x2, a.y2 - k}};
  for (const auto& sgm : seg) {
    l.p1.x = sgm[0];
    l.p1.y = sgm[1];
    l.p2.x = sgm[2];
    l.p2.y = sgm[3];
    lv_draw_line(layer, &l);
  }
}

static lv_obj_t* app_tile(lv_obj_t* parent, int w, int h) {
  lv_obj_t* t = lv_obj_create(parent);
  lv_obj_remove_style_all(t);
  lv_obj_remove_flag(t, LV_OBJ_FLAG_SCROLLABLE);
  lv_obj_set_size(t, w, h);
  lv_obj_set_flex_flow(t, LV_FLEX_FLOW_COLUMN);
  lv_obj_set_flex_align(t, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_row(t, 8, 0);
  return t;
}

static void build_launcher() {
  g_launcher = plain_screen();
  lv_obj_set_flex_flow(g_launcher, LV_FLEX_FLOW_COLUMN);

  lv_obj_t* header = box(g_launcher);
  lv_obj_set_size(header, LV_PCT(100), HEADER_H);
  lv_obj_set_style_pad_hor(header, 12, 0);
  lv_obj_set_flex_flow(header, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(header, LV_FLEX_ALIGN_SPACE_BETWEEN, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  label(header, &rb_font_20, pal::TEXT, tr(S_APPS));
  g_launcher_clock = label(header, &rb_font_20, pal::MUTED, "--:--");

  lv_obj_t* grid = box(g_launcher);
  lv_obj_set_width(grid, LV_PCT(100));
  lv_obj_set_flex_grow(grid, 1);
  lv_obj_set_style_pad_all(grid, 12, 0);
  lv_obj_set_style_pad_gap(grid, 10, 0);
  lv_obj_set_flex_flow(grid, LV_FLEX_FLOW_ROW_WRAP);
  lv_obj_set_style_pad_bottom(grid, 24, 0);  // leave the swipe hint free
  lv_obj_set_flex_align(grid, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);

  const int cols = g_landscape ? 3 : 2;
  const int tw = (g_w - 24 - 10 * (cols - 1)) / cols;
  const int th = g_landscape ? 112 : 116;

  // the usage tracker
  lv_obj_t* t = app_tile(grid, tw, th);
  lv_obj_add_flag(t, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_style_radius(t, 10, 0);
  lv_obj_set_style_bg_opa(t, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(t, C(pal::CARD), 0);
  lv_obj_set_style_bg_color(t, C(pal::CARD_EDGE), LV_STATE_PRESSED);
  lv_obj_set_style_border_width(t, 1, 0);
  lv_obj_set_style_border_color(t, C(pal::CARD_EDGE), 0);
  lv_obj_add_event_cb(t, [](lv_event_t*) { close_launcher(); }, LV_EVENT_CLICKED, nullptr);
  lv_obj_t* icon = box(t);
  lv_obj_set_size(icon, 58, 58);
  lv_obj_set_style_radius(icon, 14, 0);
  lv_obj_set_style_bg_opa(icon, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(icon, C(0x4A3426), 0);
  lv_obj_set_style_bg_grad_color(icon, C(0x2A1F18), 0);
  lv_obj_set_style_bg_grad_dir(icon, LV_GRAD_DIR_VER, 0);
  lv_obj_set_style_border_width(icon, 1, 0);
  lv_obj_set_style_border_color(icon, C(0x5A4232), 0);
  lv_obj_add_event_cb(icon, tracker_icon_draw_cb, LV_EVENT_DRAW_MAIN_END, nullptr);
  label(t, &rb_font_14, pal::TEXT, tr(S_APP_TRACKER));

  // room for the next apps
  for (int i = 1; i < cols; i++) {
    lv_obj_t* slot = app_tile(grid, tw, th);
    lv_obj_add_event_cb(slot, slot_draw_cb, LV_EVENT_DRAW_MAIN, nullptr);
  }

  lv_obj_t* hint = label(g_launcher, &rb_font_12, pal::FAINT, LV_SYMBOL_DOWN);
  lv_obj_add_flag(hint, LV_OBJ_FLAG_FLOATING);
  lv_obj_align(hint, LV_ALIGN_BOTTOM_MID, 0, -4);

  // Unattended, the display always goes back to the tracker.
  g_launcher_timeout = lv_timer_create([](lv_timer_t*) { close_launcher(); }, 45000, nullptr);
  lv_timer_pause(g_launcher_timeout);
}

static void open_launcher() {
  if (lv_screen_active() != g_home) return;
  lv_label_set_text(g_launcher_clock, lv_label_get_text(g_clock));
  lv_timer_reset(g_launcher_timeout);
  lv_timer_resume(g_launcher_timeout);
  lv_screen_load_anim(g_launcher, LV_SCR_LOAD_ANIM_MOVE_TOP, 220, 0, false);
}

bool ui_on_touch(bool pressed, int32_t x, int32_t y) {
  static bool down = false, fired = false;
  static int32_t start_y = 0;
  static lv_obj_t* start_screen = nullptr;
  if (!pressed) {
    bool was = fired;
    down = fired = false;
    return was;
  }
  if (fired) return true;  // keep the rest of this swipe away from the widgets
  if (!down) {
    down = true;
    start_y = y;
    start_screen = lv_screen_active();
    if (start_screen == g_launcher && g_launcher_timeout) lv_timer_reset(g_launcher_timeout);
    return false;
  }
  if (start_screen == g_home && lv_screen_active() == g_home && start_y >= g_h - SWIPE_ZONE &&
      start_y - y >= SWIPE_DIST) {
    fired = true;
    open_launcher();
  } else if (start_screen == g_launcher && lv_screen_active() == g_launcher && y - start_y >= SWIPE_DIST) {
    fired = true;
    close_launcher();
  }
  (void)x;
  return fired;
}

// ----------------------------------------------------------- search/setup ---
static void start_search_anim() {
  lv_anim_t a;
  lv_anim_init(&a);
  lv_anim_set_var(&a, &g_search_buddy);
  lv_anim_set_exec_cb(&a, look_anim_cb);
  lv_anim_set_values(&a, -100, 100);
  lv_anim_set_duration(&a, 1100);
  lv_anim_set_playback_duration(&a, 1100);
  lv_anim_set_playback_delay(&a, 450);
  lv_anim_set_repeat_delay(&a, 450);
  lv_anim_set_repeat_count(&a, LV_ANIM_REPEAT_INFINITE);
  lv_anim_set_path_cb(&a, lv_anim_path_ease_in_out);
  lv_anim_start(&a);
}

static void show_setup() {
  if (g_found) return;
  lv_screen_load_anim(g_setup, LV_SCR_LOAD_ANIM_MOVE_LEFT, 220, 0, false);
}

static void build_search() {
  g_search = plain_screen();
  lv_obj_set_flex_flow(g_search, LV_FLEX_FLOW_COLUMN);
  lv_obj_set_flex_align(g_search, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_row(g_search, 6, 0);

  // Room above the face so it can hop when the app shows up.
  g_search_holder = box(g_search);
  int size = g_landscape ? 76 : 92;
  lv_obj_set_size(g_search_holder, size + 8, size + 14);
  buddy_create(g_search_buddy, g_search_holder, size);
  lv_obj_align(g_search_buddy.face, LV_ALIGN_BOTTOM_MID, 0, 0);
  buddy_set_mood(g_search_buddy, Mood::Neutral);

  g_search_title = label(g_search, &rb_font_20, pal::PEACH, tr(S_SEARCH_TITLE));
  g_search_body = label(g_search, &rb_font_14, pal::MUTED, tr(S_SEARCH_BODY));
  lv_obj_set_width(g_search_body, g_landscape ? 260 : g_w - 28);
  lv_label_set_long_mode(g_search_body, LV_LABEL_LONG_WRAP);
  lv_obj_set_style_text_align(g_search_body, LV_TEXT_ALIGN_CENTER, 0);
  g_search_help = text_button(g_search, tr(S_GET_APP), false, [](lv_event_t*) { show_setup(); });
  lv_obj_set_style_margin_top(g_search_help, 4, 0);

  start_search_anim();
  // "Looking for the app", "Looking for the app.", ".." ...
  lv_timer_create(
      [](lv_timer_t*) {
        static int n = 0;
        if (g_found) return;
        n = (n + 1) % 4;
        char buf[48];
        snprintf(buf, sizeof buf, "%s%.*s", tr(S_SEARCH_TITLE), n, "...");
        lv_label_set_text(g_search_title, buf);
      },
      500, nullptr);
}

static void build_setup() {
  g_setup = plain_screen();
  lv_obj_set_style_pad_all(g_setup, g_landscape ? 12 : 8, 0);
  lv_obj_set_flex_flow(g_setup, g_landscape ? LV_FLEX_FLOW_ROW : LV_FLEX_FLOW_COLUMN);
  lv_obj_set_flex_align(g_setup, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_gap(g_setup, 12, 0);

  // Cream quiet zone around the code so phone cameras lock on quickly.
  int qr_size = g_landscape ? 112 : 104;
  lv_obj_t* qr_frame = box(g_setup);
  lv_obj_set_size(qr_frame, qr_size + 12, qr_size + 12);
  lv_obj_set_style_bg_opa(qr_frame, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(qr_frame, C(pal::TEXT), 0);
  lv_obj_set_style_radius(qr_frame, 10, 0);
  lv_obj_t* qr = lv_qrcode_create(qr_frame);
  lv_qrcode_set_size(qr, qr_size);
  lv_qrcode_set_dark_color(qr, C(pal::BG));
  lv_qrcode_set_light_color(qr, C(pal::TEXT));
  lv_qrcode_update(qr, RB_APP_URL, strlen(RB_APP_URL));
  lv_obj_center(qr);

  lv_obj_t* col = box(g_setup);
  lv_obj_set_size(col, g_landscape ? 162 : LV_PCT(100), LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(col, LV_FLEX_FLOW_COLUMN);
  lv_obj_set_flex_align(col, LV_FLEX_ALIGN_START, g_landscape ? LV_FLEX_ALIGN_START : LV_FLEX_ALIGN_CENTER,
                        g_landscape ? LV_FLEX_ALIGN_START : LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_row(col, 6, 0);
  lv_obj_t* title = label(col, &rb_font_16, pal::PEACH, tr(S_SETUP_TITLE));
  lv_obj_t* body = label(col, &rb_font_12, pal::TEXT, tr(S_SETUP_BODY));
  lv_obj_t* url = label(col, &rb_font_12, pal::PEACH, g_landscape ? RB_APP_URL_SHORT : RB_APP_URL_WIDE);
  for (lv_obj_t* l : {title, body, url}) {
    lv_obj_set_width(l, LV_PCT(100));
    lv_label_set_long_mode(l, LV_LABEL_LONG_WRAP);
    lv_obj_set_style_text_align(l, g_landscape ? LV_TEXT_ALIGN_LEFT : LV_TEXT_ALIGN_CENTER, 0);
  }
  lv_obj_t* ok = text_button(col, tr(S_SETUP_OK), true, [](lv_event_t*) {
    g_setup_seen = true;
    lv_screen_load_anim(g_search, LV_SCR_LOAD_ANIM_MOVE_RIGHT, 220, 0, false);
  });
  lv_obj_set_style_margin_top(ok, 4, 0);
  if (!g_landscape) {
    // Portrait: title, text, code, link, button in one column.
    lv_obj_set_parent(qr_frame, col);
    lv_obj_move_to_index(qr_frame, 2);
  }
}

// The app answered: the buddy cheers, then the dashboard takes over.
static void play_found() {
  if (g_found) return;
  g_found = true;
  if (lv_screen_active() != g_search) lv_screen_load_anim(g_search, LV_SCR_LOAD_ANIM_FADE_IN, 200, 0, false);
  lv_anim_delete(&g_search_buddy, look_anim_cb);
  g_search_buddy.look = 0;
  buddy_set_mood(g_search_buddy, Mood::Excited);
  g_search_buddy.ping = 255;
  lv_label_set_text(g_search_title, tr(S_FOUND_TITLE));
  lv_label_set_text(g_search_body, tr(S_FOUND_BODY));
  lv_obj_add_flag(g_search_help, LV_OBJ_FLAG_HIDDEN);

  buddy_hop(g_search_buddy, 12, 3);

  lv_timer_t* t = lv_timer_create(
      [](lv_timer_t*) { lv_screen_load_anim(g_home, LV_SCR_LOAD_ANIM_FADE_IN, 350, 0, false); }, 1700, nullptr);
  lv_timer_set_repeat_count(t, 1);
}

// ------------------------------------------------------------------- api ---
static void schedule_blink() {
  // One timer, re-armed with a random period each time it fires.
  static lv_timer_t* t = nullptr;
  if (!t) {
    t = lv_timer_create(
        [](lv_timer_t* self) {
          if (g_buddy.mood != Mood::Sleepy) buddy_eyes(g_buddy, true);
          if (g_search_buddy.face) buddy_eyes(g_search_buddy, true);
          lv_timer_create(blink_end_cb, 140, nullptr);
          lv_timer_set_period(self, 2500 + (esp_random() % 4000));
        },
        3000, nullptr);
  }
}

void ui_init(bool landscape, bool paired) {
  g_landscape = landscape;
  g_paired = paired;
  lv_display_t* d = lv_display_get_default();
  g_w = lv_display_get_horizontal_resolution(d);
  g_h = lv_display_get_vertical_resolution(d);
  build_home();
  build_launcher();
  build_search();
  build_setup();
  lv_screen_load(g_search);
  schedule_blink();
  if (!paired) {
    // Brand-new display: if the app does not answer within a few seconds it is
    // probably not installed yet; explain where to get it.
    lv_timer_t* t = lv_timer_create(
        [](lv_timer_t*) {
          if (!g_found && !g_setup_seen && lv_screen_active() == g_search) show_setup();
        },
        6000, nullptr);
    lv_timer_set_repeat_count(t, 1);
  }
  ui_set_link(LinkState::Waiting);
  ui_tick();
}

void ui_on_state() {
  if (g_state.have_data && g_state.provider_count > 0) {
    lv_obj_add_flag(g_waiting, LV_OBJ_FLAG_HIDDEN);
  } else if (g_state.have_data) {
    lv_label_set_text(g_wait_title, tr(S_NONE_TITLE));
    lv_label_set_text(g_wait_body, tr(S_NONE_BODY));
    lv_obj_remove_flag(g_waiting, LV_OBJ_FLAG_HIDDEN);
  }
  if (g_built_layout != g_state.layout_rev) {
    if (g_detail) close_detail();
    rebuild_cards();
  }
  for (int i = 0; i < g_card_count && i < g_state.provider_count; i++) {
    update_card(g_cards[i], g_state.providers[i]);
  }
  if (g_detail && g_detail_index >= 0 && g_detail_index < g_state.provider_count) {
    build_detail(g_detail_index);
  }
  if (g_state.cost.valid) {
    lv_obj_remove_flag(g_cost_btn, LV_OBJ_FLAG_HIDDEN);
    if (g_costs) build_costs();
  } else {
    lv_obj_add_flag(g_cost_btn, LV_OBJ_FLAG_HIDDEN);
    close_costs();
  }
  refresh_mood();
  g_buddy.ping = 255;  // the antenna light flashes when fresh data arrives
  // A limit was reset (use dropped a lot): the buddy cheers.
  static int last_worst = -1;
  const int worst = g_state.have_data ? worst_used() : -1;
  if (last_worst >= 60 && worst >= 0 && worst <= last_worst - 40) {
    buddy_poke(g_buddy);
    buddy_hop(g_buddy, 5, 2);
  }
  last_worst = worst;
  ui_tick();
}

void ui_tick() {
  char buf[48];
  if (g_state.clock_valid) {
    fmt_clock(now_unix(), buf, sizeof buf);
    lv_label_set_text(g_clock, buf);
  }
  for (int i = 0; i < g_card_count && i < g_state.provider_count; i++) {
    tick_card(g_cards[i], g_state.providers[i]);
  }
  int64_t newest = 0;
  for (int i = 0; i < g_state.provider_count; i++) newest = max(newest, g_state.providers[i].updated);
  fmt_age_short(newest, buf, sizeof buf);
  lv_label_set_text(g_updated, buf);
  if (g_launcher_clock) lv_label_set_text(g_launcher_clock, lv_label_get_text(g_clock));
}

void ui_set_link(LinkState link) {
  // Back from sleep or a lost link: wake up with a little hop.
  if (link == LinkState::Connected && g_found && (g_link == LinkState::Lost || g_link == LinkState::PcSleeping)) {
    buddy_poke(g_buddy);
  }
  g_link = link;
  uint32_t color = pal::FAINT;
  Str text = S_LINK_WAIT;
  switch (link) {
    case LinkState::Waiting: color = pal::FAINT; text = S_LINK_WAIT; break;
    case LinkState::Connected: color = pal::GREEN; text = S_LINK_OK; break;
    case LinkState::Lost: color = pal::AMBER; text = S_LINK_LOST; break;
    case LinkState::PcSleeping: color = pal::FAINT; text = S_LINK_SLEEP; break;
  }
  lv_obj_set_style_bg_color(g_link_dot, C(color), 0);
  lv_label_set_text(g_link_label, tr(text));
  refresh_mood();
  if (link == LinkState::Connected) play_found();
}
