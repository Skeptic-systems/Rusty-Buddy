// Rusty Buddy screen: a warm, low-glare dashboard for AI usage limits.
//
// Search: shown until the app answers; the buddy looks left and right for it.
// Setup:  first boot without the app: where to get it (QR code + link), "OK" goes to Search.
// Home:   header (buddy + mood + clock), one card per provider, footer (link, costs, refresh)
// Detail: tap a card to see every limit window of that provider with its reset time.
// Costs:  the "$" button: estimated API value per day for the last two weeks.
// Apps:   the apps button in an app's footer (or a swipe up from the bottom edge): a launcher
//         with one tile per app. The usage
//         tracker (Home) is the first app and always the one shown after start.
// Fuel:   the second app: fuel prices around the user's place, cheapest first, with a
//         sketched 24-hour curve; its chart button opens the trend page.
// Time:   the third app: time tracking. Pick a customer, the big button starts and stops
//         the timer; customers, icons and billing live in the desktop app.

#include "ui.h"

#include <Arduino.h>
#include <ctype.h>
#include <math.h>

#include <algorithm>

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
  S_APP_FUEL,
  S_FUEL_SETUP_TITLE,
  S_FUEL_SETUP_BODY,
  S_FUEL_LOADING,
  S_FUEL_CHECK,
  S_CLOSED,
  S_TREND,
  S_TREND_EMPTY,
  S_LOW_AT,
  S_OPEN,
  S_YOU,
  S_MAP_DRAWING,
  S_MAP_NONE,
  S_APP_TIME,
  S_TIME_EMPTY_TITLE,
  S_TIME_EMPTY_BODY,
  S_START,
  S_STOP,
  S_TODAY_FMT,
  S_OPEN_FMT,
  S_CUSTOMERS,
  S_RUNNING_SINCE,
  S_NO_APP,
  S_TIME_TODAY_FMT,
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
    "Fuel",
    "Where do you fill up?",
    "Enter your place in the Rusty Buddy app under Fuel.",
    "Reading prices...",
    "Check it in the app under Fuel.",
    "closed",
    "Price trend",
    "The curve fills up over the day.",
    "low %s",
    "open",
    "You",
    "Drawing the map...",
    "No map right now.",
    "Time",
    "No customers yet",
    "Add customers in the Rusty Buddy app under Time.",
    "Start",
    "Stop",
    "Today %s",
    "Open %s",
    "Customers",
    "Running since %s",
    "App not connected",
    "Today %s \xC2\xB7 %d customers",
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
    "Tanken",
    "Wo tankst du?",
    "Gib deinen Standort in der Rusty-Buddy-App unter Tanken ein.",
    "Lese Preise...",
    "Prüf das in der App unter Tanken.",
    "zu",
    "Preisverlauf",
    "Die Kurve füllt sich im Lauf des Tages.",
    "tief %s",
    "offen",
    "Du",
    "Zeichne die Karte ...",
    "Gerade keine Karte.",
    "Zeit",
    "Noch keine Kunden",
    "Leg Kunden in der Rusty-Buddy-App unter Zeit an.",
    "Start",
    "Stopp",
    "Heute %s",
    "Offen %s",
    "Kunden",
    "Läuft seit %s",
    "App nicht verbunden",
    "Heute %s \xC2\xB7 %d Kunden",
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

  // zone track
  const int zones[4] = {0, LEVEL_WARN, LEVEL_HIGH, 100};
  for (int z = 0; z < 3; z++) {
    draw_arc(layer, c, r, w, gauge_angle(zones[z]), gauge_angle(zones[z + 1]), level_color(zones[z]), LV_OPA_30,
             false);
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

// App icon of the usage tracker, drawn with a pen: a three-zone dial whose zones are
// outlined and hatched like the cost bars, and a needle with a little overshoot.
static void tracker_icon_draw_cb(lv_event_t* e) {
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  const int32_t s = lv_area_get_width(&a);
  lv_point_t c = area_center(a);
  c.y += s / 12;
  const int32_t r = s * 8 / 20;
  const int32_t w = max<int32_t>(7, s / 7);
  const int zones[4] = {0, LEVEL_WARN, LEVEL_HIGH, 100};
  for (int z = 0; z < 3; z++) {
    const uint32_t col = level_color(zones[z] + 1);
    const int32_t from = gauge_angle(zones[z]) + (z ? 4 : 0);
    const int32_t to = gauge_angle(zones[z + 1]);
    draw_arc(layer, c, r, w, from, to, col, LV_OPA_20, false);
    // hatching: slanted strokes across the band
    for (int32_t deg = from + 3; deg < to - 1; deg += 8) {
      draw_line(layer, polar(c, r - 2, deg + 4), polar(c, r - w + 2, deg), 1, col, LV_OPA_80);
    }
    // pen outline: outer and inner edge, the outer one bright
    draw_arc(layer, c, r, 2, from, to, lv_color_to_u32(lv_color_lighten(C(col), LV_OPA_40)) & 0xFFFFFF, LV_OPA_COVER,
             true);
    draw_arc(layer, c, r - w + 2, 2, from, to, col, LV_OPA_COVER, true);
  }
  // needle at about 70 %, drawn twice a hair apart like a quick pen stroke
  const lv_point_t tip = polar(c, r - w / 2, gauge_angle(70));
  draw_line(layer, c, tip, 3, pal::TEXT, LV_OPA_COVER);
  draw_line(layer, {c.x + 1, c.y}, {tip.x + 1, tip.y + 1}, 1, pal::TEXT, LV_OPA_60);
  draw_disc(layer, c, w / 2 + 2, pal::PEACH, LV_OPA_COVER);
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
    lv_label_set_text(c.arc_caption, prim->label);
  } else {
    gauge_set(c.arc, -1);
    lv_label_set_text(c.pct, "--");
    lv_label_set_text(c.arc_caption, prim ? prim->label : "");
  }

  if (sec && sec->used >= 0) {
    lv_label_set_text(c.sec_label, sec->label);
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

static void open_launcher();

// Four little rounded squares drawn with a pen: the button that opens the app overview.
static void apps_glyph_draw_cb(lv_event_t* e) {
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  lv_layer_t* layer = lv_event_get_layer(e);
  const lv_point_t c = area_center(a);
  for (int i = 0; i < 4; i++) {
    const int32_t x = c.x + (i % 2 ? 1 : -8), y = c.y + (i / 2 ? 1 : -8);
    const bool lit = i == 0;  // one app is open: its square is filled
    draw_box(layer, {x, y, x + 6, y + 6}, 2, pal::PEACH, lit ? LV_OPA_COVER : LV_OPA_TRANSP, lit ? 0 : 2, pal::PEACH);
  }
}

// The footer button that opens the app overview (the swipe up from the edge still works).
static lv_obj_t* apps_button(lv_obj_t* footer) {
  lv_obj_t* b = icon_button(footer, 38, 28, &rb_font_14, pal::PEACH, "", [](lv_event_t*) { open_launcher(); });
  lv_obj_add_event_cb(b, apps_glyph_draw_cb, LV_EVENT_DRAW_MAIN_END, nullptr);
  return b;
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
  // portrait: three footer buttons leave no room; the cards show the age of their data
  if (!g_landscape) {
    lv_obj_add_flag(g_updated, LV_OBJ_FLAG_HIDDEN);
    lv_obj_set_flex_grow(g_link_label, 1);  // keeps the buttons on the right
  }

  g_cost_btn = icon_button(footer, 38, 28, &rb_font_16, pal::PEACH, "$",
                           [](lv_event_t*) { open_costs(); });
  lv_obj_add_flag(g_cost_btn, LV_OBJ_FLAG_HIDDEN);
  icon_button(footer, 38, 28, &rb_font_14, pal::MUTED, LV_SYMBOL_REFRESH, refresh_clicked_cb);
  apps_button(footer);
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
    if (w.used >= 0) {
      snprintf(buf, sizeof buf, "%d%%", shown_value(w.used));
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

// ------------------------------------------------------------------- fuel ---
// Fuel prices around the user's place. Two tiles on top: the cheapest price now and a
// sketched curve of the last 24 hours per fuel; a tap on a tile sorts the list by that
// fuel. Below, the stations with both prices, the cheapest one ringed by hand. The
// chart button opens the trend page. Prices are tenths of a cent: 1789 = "1,78 9".
namespace fuelpal {
constexpr uint32_t PETROL = 0x8CC49A;  // green, like the nozzle
constexpr uint32_t DIESEL = 0xE8B04B;  // yellow, like the nozzle
}  // namespace fuelpal

void (*ui_on_fuel_sort)(FuelSort) = nullptr;

static lv_obj_t* g_app = nullptr;  // the app the launcher returns to (g_home, g_fuel or g_time)
static lv_obj_t* g_fuel = nullptr;
static lv_obj_t* g_fuel_sub;
static lv_obj_t* g_fuel_clock;
static lv_obj_t* g_fuel_tiles[2];  // indexed by FuelSort
static lv_obj_t* g_fuel_list;
static lv_obj_t* g_fuel_rows[MAX_STATIONS];
static lv_obj_t* g_fuel_empty;
static lv_obj_t* g_fuel_empty_title;
static lv_obj_t* g_fuel_empty_body;
static lv_obj_t* g_fuel_link_dot;
static lv_obj_t* g_fuel_updated;
static lv_obj_t* g_fuel_trend_btn;
static lv_obj_t* g_trend = nullptr;
static lv_timer_t* g_trend_timeout = nullptr;
static int g_fuel_order[MAX_STATIONS];  // station indices in list order

static constexpr int FUEL_ROW_H = 34;
static constexpr int PRICE_COL = 64;

static int16_t st_price(const Station& s, FuelSort k) { return k == FuelSort::Diesel ? s.diesel : s.petrol; }
static uint32_t fuel_color(FuelSort k) { return k == FuelSort::Diesel ? fuelpal::DIESEL : fuelpal::PETROL; }
static const int16_t* fuel_hist(FuelSort k) {
  return k == FuelSort::Diesel ? g_state.fuel.hist_diesel : g_state.fuel.hist_petrol;
}

static void fuel_name(FuelSort k, char* out, size_t n) {
  if (k == FuelSort::Diesel) {
    snprintf(out, n, "Diesel");
  } else {
    snprintf(out, n, "Super %s", g_state.fuel.petrol);
  }
}

// Cheapest price of an open station right now, 0 if none sells it.
static int fuel_cheapest(FuelSort k) {
  const FuelData& f = g_state.fuel;
  int low = 0;
  for (int i = 0; i < f.count; i++) {
    int p = st_price(f.st[i], k);
    if (f.st[i].open && p > 0 && (!low || p < low)) low = p;
  }
  return low;
}

// List order: open before closed, then by the chosen fuel's price, then by distance.
static void fuel_sort() {
  const FuelData& f = g_state.fuel;
  for (int i = 0; i < f.count; i++) g_fuel_order[i] = i;
  auto key_less = [&](int a, int b) {
    const Station& x = f.st[a];
    const Station& y = f.st[b];
    if (x.open != y.open) return x.open;
    int px = st_price(x, f.sort), py = st_price(y, f.sort);
    if ((px > 0) != (py > 0)) return px > 0;
    if (px != py) return px < py;
    return x.dist < y.dist;
  };
  for (int i = 1; i < f.count; i++) {
    int v = g_fuel_order[i], j = i - 1;
    while (j >= 0 && key_less(v, g_fuel_order[j])) {
      g_fuel_order[j + 1] = g_fuel_order[j];
      j--;
    }
    g_fuel_order[j + 1] = v;
  }
}

static int32_t text_w(const char* t, const lv_font_t* f) {
  lv_point_t s;
  lv_text_get_size(&s, t, f, 0, 0, LV_COORD_MAX, LV_TEXT_FLAG_NONE);
  return s.x;
}

static void draw_text(lv_layer_t* layer, const lv_area_t& a, const char* t, const lv_font_t* f, uint32_t color,
                      lv_opa_t opa = LV_OPA_COVER, lv_text_align_t align = LV_TEXT_ALIGN_LEFT) {
  lv_draw_label_dsc_t d;
  lv_draw_label_dsc_init(&d);
  d.font = f;
  d.color = C(color);
  d.opa = opa;
  d.text = t;
  d.text_local = 1;
  d.align = align;
  lv_draw_label(layer, &d, &a);
}

// Shortens `src` with a trailing ".." until it fits `maxw` (UTF-8 safe).
static void fit_text(const char* src, const lv_font_t* f, int32_t maxw, char* out, size_t n) {
  snprintf(out, n, "%s", src);
  if (text_w(out, f) <= maxw) return;
  size_t len = strlen(out);
  char tmp[64];
  while (len > 0) {
    do {
      len--;
    } while (len > 0 && ((unsigned char)out[len] & 0xC0) == 0x80);
    out[len] = 0;
    while (len > 0 && out[len - 1] == ' ') out[--len] = 0;
    snprintf(tmp, sizeof tmp, "%s..", out);
    if (text_w(tmp, f) <= maxw) break;
  }
  snprintf(out, n, "%s", tmp);
}

// A price the way German price boards write it: "1,78" with the tenth of a cent
// raised and small. Drawn left from `x` or, with `right`, ending at `x`; vertically
// centred on `cy`. Returns the area it took.
static lv_area_t draw_price(lv_layer_t* layer, int32_t x, int32_t cy, int milli, const lv_font_t* big,
                            const lv_font_t* small, uint32_t color, bool right, lv_opa_t opa = LV_OPA_COVER) {
  char main_t[12], sup[4];
  if (milli > 0) {
    snprintf(main_t, sizeof main_t, "%d%c%02d", milli / 1000, g_state.lang == Lang::De ? ',' : '.', (milli / 10) % 100);
    snprintf(sup, sizeof sup, "%d", milli % 10);
  } else {
    snprintf(main_t, sizeof main_t, "--");
    sup[0] = 0;
  }
  const int32_t wm = text_w(main_t, big);
  const int32_t ws = sup[0] ? text_w(sup, small) + 1 : 0;
  const int32_t hb = lv_font_get_line_height(big);
  const int32_t x1 = right ? x - wm - ws : x;
  const lv_area_t am = {x1, cy - hb / 2, x1 + wm - 1, cy - hb / 2 + hb - 1};
  draw_text(layer, am, main_t, big, milli > 0 ? color : pal::FAINT, opa);
  if (sup[0]) {
    const int32_t hs = lv_font_get_line_height(small);
    const int32_t top = am.y1 + (hb - hs) / 4;  // raised: sits on the cap line
    draw_text(layer, {am.x2 + 2, top, am.x2 + 2 + ws, top + hs - 1}, sup, small, color, opa);
  }
  return {am.x1, am.y1, am.x2 + ws, am.y2};
}

// A loop drawn around something with a pen: a bit uneven, the end runs past the start.
static void pen_loop(lv_layer_t* layer, lv_point_t c, int32_t rx, int32_t ry, uint32_t color, int32_t w) {
  constexpr int N = 30;
  lv_point_t prev = {0, 0};
  for (int i = 0; i <= N; i++) {
    const float a = 3.6f + (6.2832f + 0.8f) * i / N;
    const float wob = 1.0f + 0.06f * sinf(a * 2.0f + 0.7f) + 0.07f * i / N;  // spirals out a little
    const lv_point_t p = pt(c.x + cosf(a) * rx * wob, c.y + sinf(a) * ry * wob);
    if (i) draw_line(layer, prev, p, w, color, LV_OPA_COVER);
    prev = p;
  }
}

// Price range of a history (non-zero values) widened so small moves do not look huge.
static void hist_range(const int16_t* const* hs, int count, int& lo, int& hi) {
  lo = 0;
  hi = 0;
  for (int k = 0; k < count; k++) {
    for (int i = 0; i < FUEL_SLOTS; i++) {
      int v = hs[k][i];
      if (v <= 0) continue;
      if (!lo || v < lo) lo = v;
      if (v > hi) hi = v;
    }
  }
  if (!lo) return;
  const int min_span = 60;  // 6 cents
  if (hi - lo < min_span) {
    int mid = (hi + lo) / 2;
    lo = mid - min_span / 2;
    hi = mid + min_span / 2;
  }
  int pad = (hi - lo) / 8;
  lo -= pad;
  hi += pad;
}

static int hist_points(const int16_t* v) {
  int n = 0;
  for (int i = 0; i < FUEL_SLOTS; i++) n += v[i] > 0;
  return n;
}

// The price curve: a pen line with hatching under it and a dot for "now".
static void draw_curve(lv_layer_t* layer, const lv_area_t& a, const int16_t* v, int lo, int hi, uint32_t color,
                       int32_t w, bool fill, bool now_dot) {
  const int span = max(1, hi - lo);
  const int32_t aw = lv_area_get_width(&a) - 1, ah = lv_area_get_height(&a) - 1;
  auto X = [&](int i) { return a.x1 + (int32_t)((int64_t)aw * i / (FUEL_SLOTS - 1)); };
  auto Y = [&](int p) { return a.y2 - (int32_t)((int64_t)ah * (p - lo) / span); };
  if (fill) {
    // pen hatching: short vertical strokes, every third pixel
    for (int i = 0; i + 1 < FUEL_SLOTS; i++) {
      if (v[i] <= 0 || v[i + 1] <= 0) continue;
      const int32_t x1 = X(i), x2 = X(i + 1), y1 = Y(v[i]), y2 = Y(v[i + 1]);
      for (int32_t x = x1 + (3 - (x1 - a.x1) % 3) % 3; x < x2; x += 3) {
        const int32_t y = y1 + (y2 - y1) * (x - x1) / max<int32_t>(1, x2 - x1);
        if (a.y2 - y > 3) draw_line(layer, {x, y + w}, {x, a.y2}, 1, color, LV_OPA_40);
      }
    }
  }
  int last = -1;
  for (int i = 0; i + 1 < FUEL_SLOTS; i++) {
    if (v[i] <= 0 || v[i + 1] <= 0) continue;
    draw_line(layer, {X(i), Y(v[i])}, {X(i + 1), Y(v[i + 1])}, w, color, LV_OPA_COVER);
  }
  for (int i = FUEL_SLOTS - 1; i >= 0; i--) {
    if (v[i] > 0) {
      last = i;
      break;
    }
  }
  if (last >= 0 && now_dot) {
    const lv_point_t p = {X(last), Y(v[last])};
    draw_disc(layer, p, w + 3, color, LV_OPA_30);
    draw_disc(layer, p, w + 1, color, LV_OPA_COVER);
  }
}

// The fuel app's logo: a pump drawn with a pen. Hatched body with a bright top edge,
// a window, the base, the hose and the nozzle. Same design as in the desktop app.
static void draw_pump(lv_layer_t* layer, const lv_area_t& box_a, uint32_t color, uint32_t bg) {
  const float s = (float)min(lv_area_get_width(&box_a), lv_area_get_height(&box_a));
  const lv_point_t c = area_center(box_a);
  const float ox = c.x - s / 2, oy = c.y - s / 2;
  auto P = [&](float x, float y) { return pt(ox + x * s, oy + y * s); };
  const int32_t lw = max<int32_t>(2, lroundf(s / 16));
  const lv_point_t b1 = P(0.18f, 0.14f), b2 = P(0.62f, 0.86f);
  const lv_area_t body = {b1.x, b1.y, b2.x, b2.y};
  const int32_t rad = max<int32_t>(2, lroundf(s / 11));
  draw_box(layer, body, rad, color, LV_OPA_20, 0, 0);
  const lv_area_t inner = {body.x1 + lw, body.y1 + lw, body.x2 - lw, body.y2 - lw};
  hatch(layer, inner, color, LV_OPA_60);
  draw_box(layer, body, rad, color, LV_OPA_TRANSP, lw, color);
  // bright pencil edge on top
  draw_line(layer, {body.x1 + rad, body.y1 + lw / 2}, {body.x2 - rad, body.y1 + lw / 2}, lw,
            lv_color_to_u32(lv_color_lighten(C(color), LV_OPA_50)) & 0xFFFFFF, LV_OPA_COVER);
  // window with the price
  const lv_point_t w1 = P(0.27f, 0.26f), w2 = P(0.53f, 0.46f);
  draw_box(layer, {w1.x, w1.y, w2.x, w2.y}, max<int32_t>(1, rad / 2), bg, LV_OPA_COVER, max<int32_t>(1, lw - 1), color);
  // base
  draw_line(layer, P(0.08f, 0.88f), P(0.72f, 0.88f), lw + 1, color, LV_OPA_COVER);
  // hose: out of the side, down, back up to the nozzle holder
  const lv_point_t hose[] = {P(0.62f, 0.32f), P(0.73f, 0.32f), P(0.80f, 0.40f), P(0.80f, 0.68f),
                             P(0.85f, 0.74f), P(0.90f, 0.68f), P(0.90f, 0.32f)};
  for (size_t i = 0; i + 1 < sizeof hose / sizeof hose[0]; i++) draw_line(layer, hose[i], hose[i + 1], lw, color, LV_OPA_COVER);
  draw_line(layer, P(0.84f, 0.31f), P(0.95f, 0.19f), lw + 1, color, LV_OPA_COVER);
}

static void pump_mark_draw_cb(lv_event_t* e) {
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  draw_pump(lv_event_get_layer(e), a, (uint32_t)(uintptr_t)lv_event_get_user_data(e), pal::BG);
}

static void fuel_tile_draw_cb(lv_event_t* e) {
  lv_obj_t* obj = (lv_obj_t*)lv_event_get_target(e);
  lv_layer_t* layer = lv_event_get_layer(e);
  const FuelSort k = (FuelSort)(intptr_t)lv_event_get_user_data(e);
  const bool sel = g_state.fuel.sort == k;
  const uint32_t col = fuel_color(k);
  lv_area_t a;
  lv_obj_get_coords(obj, &a);
  const int32_t w = lv_area_get_width(&a);

  if (sel) {
    // chosen: the drawn look of the desktop chips, a hatched wash with a bright edge
    hatch(layer, {a.x1 + 3, a.y1 + 3, a.x2 - 3, a.y2 - 3}, col, LV_OPA_10);
    draw_line(layer, {a.x1 + 8, a.y1 + 1}, {a.x2 - 8, a.y1 + 1}, 2, col, LV_OPA_COVER);
  }
  char name[16];
  fuel_name(k, name, sizeof name);
  draw_disc(layer, {a.x1 + 13, a.y1 + 14}, 4, col, LV_OPA_COVER);
  draw_text(layer, {a.x1 + 22, a.y1 + 6, a.x2 - 4, a.y1 + 22}, name, &rb_font_12, sel ? pal::TEXT : pal::MUTED);
  const bool roomy = w >= 140;
  draw_price(layer, a.x1 + 9, a.y2 - 18, fuel_cheapest(k), roomy ? &rb_font_20 : &rb_font_16, &rb_font_12,
             sel ? pal::TEXT : pal::MUTED, false);

  // the last 24 hours, sketched on the right
  const int16_t* h = fuel_hist(k);
  if (hist_points(h) >= 2) {
    int lo, hi;
    hist_range(&h, 1, lo, hi);
    const lv_area_t sp = {a.x1 + w * 54 / 100, a.y1 + 10, a.x2 - 9, a.y2 - 9};
    draw_curve(layer, sp, h, lo, hi, col, 2, true, true);
  }
}

static void fuel_tile_clicked_cb(lv_event_t* e) {
  const FuelSort k = (FuelSort)(intptr_t)lv_event_get_user_data(e);
  if (g_state.fuel.sort == k) return;
  g_state.fuel.sort = k;
  if (ui_on_fuel_sort) ui_on_fuel_sort(k);
  ui_on_fuel();
  lv_obj_scroll_to_y(g_fuel_list, 0, LV_ANIM_ON);
}

static void fuel_row_draw_cb(lv_event_t* e) {
  lv_obj_t* obj = (lv_obj_t*)lv_event_get_target(e);
  lv_layer_t* layer = lv_event_get_layer(e);
  const int slot = (int)(intptr_t)lv_event_get_user_data(e);
  const FuelData& f = g_state.fuel;
  if (slot >= f.count) return;
  const Station& s = f.st[g_fuel_order[slot]];
  lv_area_t a;
  lv_obj_get_coords(obj, &a);
  const lv_opa_t opa = s.open ? LV_OPA_COVER : LV_OPA_50;
  const int32_t cy = (a.y1 + a.y2) / 2;
  const int32_t text_right = a.x2 - 2 * PRICE_COL - 4;

  char buf[64], fit[64];
  fit_text(s.name, &rb_font_14, text_right - a.x1 - 4, fit, sizeof fit);
  draw_text(layer, {a.x1 + 4, a.y1 + 2, text_right, a.y1 + 19}, fit, &rb_font_14, pal::TEXT, opa);
  const char sep = g_state.lang == Lang::De ? ',' : '.';
  if (s.open) {
    snprintf(buf, sizeof buf, "%d%c%d km \xC2\xB7 %s", s.dist / 10, sep, s.dist % 10, s.street);
  } else {
    snprintf(buf, sizeof buf, "%s \xC2\xB7 %d%c%d km", tr(S_CLOSED), s.dist / 10, sep, s.dist % 10);
  }
  fit_text(buf, &rb_font_12, text_right - a.x1 - 4, fit, sizeof fit);
  draw_text(layer, {a.x1 + 4, a.y1 + 19, text_right, a.y2}, fit, &rb_font_12, s.open ? pal::MUTED : pal::FAINT, opa);

  // prices in the order of the tiles: petrol, then diesel
  for (FuelSort k : {FuelSort::Petrol, FuelSort::Diesel}) {
    const bool sel = f.sort == k;
    const int32_t right = a.x2 - (k == FuelSort::Petrol ? PRICE_COL : 0) - 10;
    const int price = st_price(s, k);
    const lv_area_t pa = draw_price(layer, right, cy, price, sel ? &rb_font_16 : &rb_font_14, &rb_font_12,
                                    sel ? pal::TEXT : pal::MUTED, true, opa);
    if (sel && s.open && price > 0 && price == fuel_cheapest(k)) {
      pen_loop(layer, area_center(pa), lv_area_get_width(&pa) / 2 + 7, lv_area_get_height(&pa) / 2 + 2,
               fuel_color(k), 2);
    }
  }
  // dashed rule between rows
  if (slot + 1 < f.count) {
    lv_draw_line_dsc_t l;
    lv_draw_line_dsc_init(&l);
    l.color = C(pal::CARD_EDGE);
    l.width = 1;
    l.dash_width = 4;
    l.dash_gap = 3;
    l.p1.x = a.x1 + 4;
    l.p1.y = a.y2;
    l.p2.x = a.x2 - 4;
    l.p2.y = a.y2;
    lv_draw_line(layer, &l);
  }
}

// Little chart glyph for the trend button: a zigzag over a baseline.
static void trend_glyph_draw_cb(lv_event_t* e) {
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  lv_layer_t* layer = lv_event_get_layer(e);
  const lv_point_t c = area_center(a);
  const lv_point_t p[] = {{c.x - 9, c.y + 2}, {c.x - 4, c.y - 3}, {c.x + 1, c.y + 1}, {c.x + 8, c.y - 6}};
  for (int i = 0; i < 3; i++) draw_line(layer, p[i], p[i + 1], 2, pal::PEACH, LV_OPA_COVER);
  draw_line(layer, {c.x - 10, c.y + 7}, {c.x + 10, c.y + 7}, 1, pal::MUTED, LV_OPA_COVER);
}

static void open_trend();
static void open_station(int slot);

static void build_fuel() {
  g_fuel = lv_obj_create(nullptr);
  lv_obj_remove_style_all(g_fuel);
  lv_obj_set_style_bg_opa(g_fuel, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(g_fuel, C(pal::BG), 0);
  lv_obj_set_flex_flow(g_fuel, LV_FLEX_FLOW_COLUMN);
  lv_obj_remove_flag(g_fuel, LV_OBJ_FLAG_SCROLLABLE);

  // header: logo, title and place, clock
  lv_obj_t* header = box(g_fuel);
  lv_obj_set_size(header, LV_PCT(100), HEADER_H);
  lv_obj_set_style_pad_hor(header, 10, 0);
  lv_obj_set_flex_flow(header, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(header, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(header, 8, 0);
  lv_obj_t* logo = box(header);
  lv_obj_set_size(logo, 30, 30);
  lv_obj_add_event_cb(logo, pump_mark_draw_cb, LV_EVENT_DRAW_MAIN, (void*)(uintptr_t)pal::PEACH);
  lv_obj_t* titles = box(header);
  lv_obj_set_flex_grow(titles, 1);
  lv_obj_set_height(titles, LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(titles, LV_FLEX_FLOW_COLUMN);
  label(titles, &rb_font_14, pal::TEXT, tr(S_APP_FUEL));
  g_fuel_sub = label(titles, &rb_font_12, pal::MUTED);
  lv_obj_set_width(g_fuel_sub, LV_PCT(100));
  lv_label_set_long_mode(g_fuel_sub, LV_LABEL_LONG_DOT);
  g_fuel_clock = label(header, &rb_font_20, pal::TEXT, "--:--");

  // tiles
  lv_obj_t* tiles = box(g_fuel);
  lv_obj_set_size(tiles, LV_PCT(100), g_landscape ? 56 : 64);
  lv_obj_set_style_pad_hor(tiles, 8, 0);
  lv_obj_set_style_pad_column(tiles, 8, 0);
  lv_obj_set_flex_flow(tiles, LV_FLEX_FLOW_ROW);
  for (FuelSort k : {FuelSort::Petrol, FuelSort::Diesel}) {
    lv_obj_t* t = lv_obj_create(tiles);
    lv_obj_remove_style_all(t);
    lv_obj_remove_flag(t, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_add_flag(t, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_set_flex_grow(t, 1);
    lv_obj_set_height(t, LV_PCT(100));
    lv_obj_set_style_radius(t, 10, 0);
    lv_obj_set_style_bg_opa(t, LV_OPA_COVER, 0);
    lv_obj_set_style_bg_color(t, C(pal::CARD), 0);
    lv_obj_set_style_bg_color(t, C(pal::CARD_EDGE), LV_STATE_PRESSED);
    lv_obj_set_style_border_width(t, 1, 0);
    lv_obj_set_style_border_color(t, C(pal::CARD_EDGE), 0);
    lv_obj_add_event_cb(t, fuel_tile_draw_cb, LV_EVENT_DRAW_MAIN_END, (void*)(intptr_t)k);
    lv_obj_add_event_cb(t, fuel_tile_clicked_cb, LV_EVENT_CLICKED, (void*)(intptr_t)k);
    g_fuel_tiles[(int)k] = t;
  }

  // station list
  g_fuel_list = box(g_fuel);
  lv_obj_set_width(g_fuel_list, LV_PCT(100));
  lv_obj_set_flex_grow(g_fuel_list, 1);
  lv_obj_set_style_pad_hor(g_fuel_list, 6, 0);
  lv_obj_set_style_pad_top(g_fuel_list, 2, 0);
  lv_obj_set_flex_flow(g_fuel_list, LV_FLEX_FLOW_COLUMN);
  lv_obj_add_flag(g_fuel_list, LV_OBJ_FLAG_SCROLLABLE);
  lv_obj_add_flag(g_fuel_list, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_scroll_dir(g_fuel_list, LV_DIR_VER);
  lv_obj_set_scroll_snap_y(g_fuel_list, LV_SCROLL_SNAP_START);
  lv_obj_set_scrollbar_mode(g_fuel_list, LV_SCROLLBAR_MODE_OFF);
  for (int i = 0; i < MAX_STATIONS; i++) {
    lv_obj_t* r = box(g_fuel_list);
    lv_obj_set_size(r, LV_PCT(100), FUEL_ROW_H);
    lv_obj_add_flag(r, LV_OBJ_FLAG_SNAPPABLE);
    lv_obj_add_event_cb(r, fuel_row_draw_cb, LV_EVENT_DRAW_MAIN, (void*)(intptr_t)i);
    lv_obj_add_flag(r, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_set_style_radius(r, 6, 0);
    lv_obj_set_style_bg_color(r, C(pal::CARD), LV_STATE_PRESSED);
    lv_obj_set_style_bg_opa(r, LV_OPA_COVER, LV_STATE_PRESSED);
    lv_obj_add_event_cb(r, [](lv_event_t* e) { open_station((int)(intptr_t)lv_event_get_user_data(e)); },
                        LV_EVENT_CLICKED, (void*)(intptr_t)i);
    lv_obj_add_flag(r, LV_OBJ_FLAG_HIDDEN);
    g_fuel_rows[i] = r;
  }

  // empty state over tiles and list
  g_fuel_empty = box(g_fuel);
  lv_obj_add_flag(g_fuel_empty, LV_OBJ_FLAG_FLOATING);
  lv_obj_set_size(g_fuel_empty, LV_PCT(100), g_h - HEADER_H - FOOTER_H);
  lv_obj_set_pos(g_fuel_empty, 0, HEADER_H);
  lv_obj_set_style_bg_opa(g_fuel_empty, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(g_fuel_empty, C(pal::BG), 0);
  lv_obj_set_style_pad_hor(g_fuel_empty, 16, 0);
  lv_obj_set_flex_flow(g_fuel_empty, LV_FLEX_FLOW_COLUMN);
  lv_obj_set_flex_align(g_fuel_empty, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_row(g_fuel_empty, 6, 0);
  lv_obj_t* big = box(g_fuel_empty);
  lv_obj_set_size(big, 64, 64);
  lv_obj_add_event_cb(big, pump_mark_draw_cb, LV_EVENT_DRAW_MAIN, (void*)(uintptr_t)pal::PEACH);
  g_fuel_empty_title = label(g_fuel_empty, &rb_font_20, pal::PEACH);
  g_fuel_empty_body = label(g_fuel_empty, &rb_font_14, pal::MUTED);
  lv_obj_set_width(g_fuel_empty_body, LV_PCT(100));
  lv_label_set_long_mode(g_fuel_empty_body, LV_LABEL_LONG_WRAP);
  lv_obj_set_style_text_align(g_fuel_empty_body, LV_TEXT_ALIGN_CENTER, 0);

  // footer
  lv_obj_t* footer = box(g_fuel);
  lv_obj_set_size(footer, LV_PCT(100), FOOTER_H);
  lv_obj_set_style_pad_hor(footer, 10, 0);
  lv_obj_set_flex_flow(footer, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(footer, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(footer, 6, 0);
  g_fuel_link_dot = dot(footer, 7, pal::FAINT);
  g_fuel_updated = label(footer, &rb_font_12, pal::MUTED);
  lv_obj_set_flex_grow(g_fuel_updated, 1);
  lv_label_set_long_mode(g_fuel_updated, LV_LABEL_LONG_DOT);
  g_fuel_trend_btn = icon_button(footer, 38, 28, &rb_font_14, pal::PEACH, "", [](lv_event_t*) { open_trend(); });
  lv_obj_add_event_cb(g_fuel_trend_btn, trend_glyph_draw_cb, LV_EVENT_DRAW_MAIN_END, nullptr);
  apps_button(footer);
}

static void fuel_tick() {
  if (!g_fuel) return;
  lv_label_set_text(g_fuel_clock, lv_label_get_text(g_clock));
  const FuelData& f = g_state.fuel;
  char when[12] = "", buf[64];
  if (f.updated > 0 && g_state.clock_valid) fmt_clock(f.updated, when, sizeof when);
  if (f.count > 0 && f.err[0]) {
    // old prices, new problem (offline): say both
    snprintf(buf, sizeof buf, "%s \xC2\xB7 %s %s", f.err, tr(S_UPDATED), when);
    lv_obj_set_style_text_color(g_fuel_updated, C(pal::AMBER), 0);
  } else {
    snprintf(buf, sizeof buf, when[0] ? "%s %s" : "", tr(S_UPDATED), when);
    lv_obj_set_style_text_color(g_fuel_updated, C(pal::MUTED), 0);
  }
  lv_label_set_text(g_fuel_updated, buf);
}

// --------------------------------------------------------------- trend page --
static void close_trend() {
  if (!g_trend) return;
  if (g_trend_timeout) {
    lv_timer_delete(g_trend_timeout);
    g_trend_timeout = nullptr;
  }
  lv_obj_t* old = g_trend;
  g_trend = nullptr;
  lv_screen_load_anim(g_fuel, LV_SCR_LOAD_ANIM_MOVE_BOTTOM, 180, 0, false);
  lv_obj_delete_delayed(old, 250);
}

// Start time of a history slot, rounded to the half hour.
static int64_t slot_time(int i) {
  int64_t t = now_unix() - (int64_t)(FUEL_SLOTS - i) * 1800;
  return t / 1800 * 1800;
}

static int hist_low_index(const int16_t* v) {
  int best = -1;
  for (int i = 0; i < FUEL_SLOTS; i++) {
    if (v[i] > 0 && (best < 0 || v[i] <= v[best])) best = i;  // latest of equal lows
  }
  return best;
}

static void trend_chart_draw_cb(lv_event_t* e) {
  const FuelData& f = g_state.fuel;
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  const FuelSort sel = f.sort;
  const FuelSort other = sel == FuelSort::Diesel ? FuelSort::Petrol : FuelSort::Diesel;
  const int16_t* hs[2] = {fuel_hist(sel), fuel_hist(other)};
  if (hist_points(hs[0]) < 2 && hist_points(hs[1]) < 2) {
    draw_text(layer, {a.x1, (a.y1 + a.y2) / 2 - 8, a.x2, (a.y1 + a.y2) / 2 + 10}, tr(S_TREND_EMPTY), &rb_font_14,
              pal::MUTED, LV_OPA_COVER, LV_TEXT_ALIGN_CENTER);
    return;
  }
  int lo, hi;
  hist_range(hs, 2, lo, hi);
  const lv_area_t p = {a.x1 + 2, a.y1 + 22, a.x2 - 6, a.y2 - 4};

  // guide lines every 5 cents, dashed like the cost chart's average
  lv_draw_line_dsc_t l;
  lv_draw_line_dsc_init(&l);
  l.color = C(pal::CARD_EDGE);
  l.width = 1;
  l.dash_width = 4;
  l.dash_gap = 3;
  const int span = max(1, hi - lo);
  for (int g = (lo / 50 + 1) * 50; g < hi; g += 50) {
    const int32_t y = p.y2 - (int32_t)((int64_t)(lv_area_get_height(&p) - 1) * (g - lo) / span);
    l.p1.x = p.x1;
    l.p1.y = y;
    l.p2.x = p.x2;
    l.p2.y = y;
    lv_draw_line(layer, &l);
    char t[12];
    snprintf(t, sizeof t, "%d%c%02d", g / 1000, g_state.lang == Lang::De ? ',' : '.', (g / 10) % 100);
    draw_text(layer, {p.x1, y - 15, p.x1 + 40, y - 1}, t, &rb_font_12, pal::FAINT);
  }

  draw_curve(layer, p, hs[1], lo, hi, fuel_color(other), 2, false, true);
  draw_curve(layer, p, hs[0], lo, hi, fuel_color(sel), 3, true, true);

  // the day's low of the chosen fuel: ringed, with its price and time on a pill
  const int li = hist_low_index(hs[0]);
  if (li >= 0) {
    const int32_t x = p.x1 + (int32_t)((int64_t)(lv_area_get_width(&p) - 1) * li / (FUEL_SLOTS - 1));
    const int32_t y = p.y2 - (int32_t)((int64_t)(lv_area_get_height(&p) - 1) * (hs[0][li] - lo) / span);
    pen_loop(layer, {x, y}, 8, 7, pal::TEXT, 2);
    char when[12];
    fmt_clock(slot_time(li), when, sizeof when);
    // pill under the low, kept inside the chart
    const int32_t pw = 84, ph = 20;
    int32_t px = max(p.x1, min(x - pw / 2, p.x2 - pw));
    int32_t py = min(y + 12, p.y2 - ph);
    if (py < y + 8) py = y - 12 - ph;
    const lv_area_t pill = {px, py, px + pw - 1, py + ph - 1};
    draw_box(layer, pill, 6, pal::BG, LV_OPA_COVER, 1, pal::CARD_EDGE);
    const lv_area_t pr = draw_price(layer, px + 6, py + ph / 2, hs[0][li], &rb_font_14, &rb_font_12, pal::TEXT, false);
    draw_text(layer, {pr.x2 + 6, py + 3, pill.x2 - 4, pill.y2}, when, &rb_font_12, pal::MUTED);
  }
}

static void build_trend() {
  const FuelData& f = g_state.fuel;
  lv_obj_t* scr = plain_screen();
  lv_obj_set_flex_flow(scr, LV_FLEX_FLOW_COLUMN);
  lv_obj_add_flag(scr, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_add_event_cb(scr, [](lv_event_t*) { close_trend(); }, LV_EVENT_CLICKED, nullptr);

  lv_obj_t* header = box(scr);
  lv_obj_set_size(header, LV_PCT(100), 40);
  lv_obj_set_style_pad_hor(header, 8, 0);
  lv_obj_set_flex_flow(header, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(header, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(header, 8, 0);
  icon_button(header, 40, 32, &rb_font_16, pal::TEXT, LV_SYMBOL_LEFT, [](lv_event_t*) { close_trend(); });
  lv_obj_t* title = label(header, &rb_font_20, pal::TEXT, tr(S_TREND));
  lv_obj_set_flex_grow(title, 1);
  label(header, &rb_font_12, pal::MUTED, "24 h");

  lv_obj_t* area = box(scr);
  lv_obj_set_width(area, LV_PCT(100));
  lv_obj_set_flex_grow(area, 1);
  lv_obj_set_style_pad_hor(area, 10, 0);
  lv_obj_set_flex_flow(area, LV_FLEX_FLOW_COLUMN);
  lv_obj_t* ch = box(area);
  lv_obj_set_width(ch, LV_PCT(100));
  lv_obj_set_flex_grow(ch, 1);
  lv_obj_add_event_cb(ch, trend_chart_draw_cb, LV_EVENT_DRAW_MAIN, nullptr);

  lv_obj_t* xrow = box(area);
  lv_obj_set_size(xrow, LV_PCT(100), LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(xrow, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(xrow, LV_FLEX_ALIGN_SPACE_BETWEEN, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  char t[12];
  fmt_clock(slot_time(0), t, sizeof t);
  label(xrow, &rb_font_12, pal::MUTED, t);
  fmt_clock(slot_time(FUEL_SLOTS / 2), t, sizeof t);
  label(xrow, &rb_font_12, pal::MUTED, t);
  label(xrow, &rb_font_12, pal::MUTED, tr(S_NOW));

  // legend: which line is which, and when each was cheapest
  lv_obj_t* legend = box(scr);
  lv_obj_set_size(legend, LV_PCT(100), LV_SIZE_CONTENT);
  lv_obj_set_style_pad_hor(legend, 10, 0);
  lv_obj_set_style_pad_ver(legend, 5, 0);
  lv_obj_set_style_pad_column(legend, 6, 0);
  lv_obj_set_style_pad_row(legend, 2, 0);
  lv_obj_set_flex_flow(legend, LV_FLEX_FLOW_ROW_WRAP);
  lv_obj_set_flex_align(legend, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  for (FuelSort k : {f.sort, f.sort == FuelSort::Diesel ? FuelSort::Petrol : FuelSort::Diesel}) {
    lv_obj_t* item = box(legend);  // dot and text stay together when the row wraps
    lv_obj_set_size(item, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(item, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(item, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(item, 6, 0);
    dot(item, 8, fuel_color(k));
    char name[16], line[48], when[12];
    fuel_name(k, name, sizeof name);
    const int li = hist_low_index(fuel_hist(k));
    if (li >= 0) {
      fmt_clock(slot_time(li), when, sizeof when);
      char low[24];
      snprintf(low, sizeof low, tr(S_LOW_AT), when);
      snprintf(line, sizeof line, "%s %s%s", name, low, k == f.sort ? "   " : "");
    } else {
      snprintf(line, sizeof line, "%s%s", name, k == f.sort ? "   " : "");
    }
    label(item, &rb_font_12, k == f.sort ? pal::TEXT : pal::MUTED, line);
  }
  lv_obj_t* src = label(scr, &rb_font_12, pal::FAINT, "MTS-K \xC2\xB7 Tankerk\xC3\xB6nig \xC2\xB7 TankPuls");
  lv_obj_add_flag(src, LV_OBJ_FLAG_FLOATING);
  lv_obj_align(src, LV_ALIGN_TOP_RIGHT, -10, 42);

  lv_obj_t* old = g_trend;
  g_trend = scr;
  lv_screen_load_anim(scr, old ? LV_SCR_LOAD_ANIM_NONE : LV_SCR_LOAD_ANIM_MOVE_TOP, old ? 0 : 180, 0, false);
  if (old) lv_obj_delete_delayed(old, 100);
}

static void open_trend() {
  build_trend();
  if (g_trend_timeout) lv_timer_delete(g_trend_timeout);
  g_trend_timeout = lv_timer_create([](lv_timer_t*) { close_trend(); }, 45000, nullptr);
  lv_timer_set_repeat_count(g_trend_timeout, 1);
  lv_timer_set_auto_delete(g_trend_timeout, false);
}

void ui_on_fuel() {
  if (!g_fuel) return;
  const FuelData& f = g_state.fuel;
  char buf[64];
  if (f.set && f.place[0]) {
    snprintf(buf, sizeof buf, "%s \xC2\xB7 %d km", f.place, f.radius);
    lv_label_set_text(g_fuel_sub, buf);
  } else {
    lv_label_set_text(g_fuel_sub, "");
  }
  fuel_sort();
  for (int i = 0; i < MAX_STATIONS; i++) {
    if (i < f.count) {
      lv_obj_remove_flag(g_fuel_rows[i], LV_OBJ_FLAG_HIDDEN);
    } else {
      lv_obj_add_flag(g_fuel_rows[i], LV_OBJ_FLAG_HIDDEN);
    }
    lv_obj_invalidate(g_fuel_rows[i]);
  }
  for (lv_obj_t* t : g_fuel_tiles) lv_obj_invalidate(t);

  // nothing to list: say why
  if (f.count > 0) {
    lv_obj_add_flag(g_fuel_empty, LV_OBJ_FLAG_HIDDEN);
  } else {
    const char* title;
    const char* body;
    if (!f.received || !f.set) {
      title = tr(S_FUEL_SETUP_TITLE);
      body = tr(S_FUEL_SETUP_BODY);
    } else if (f.err[0]) {
      title = f.err;
      body = tr(S_FUEL_CHECK);
    } else {
      title = tr(S_FUEL_LOADING);
      body = "";
    }
    lv_label_set_text(g_fuel_empty_title, title);
    lv_label_set_text(g_fuel_empty_body, body);
    lv_obj_remove_flag(g_fuel_empty, LV_OBJ_FLAG_HIDDEN);
  }
  if (f.count > 0) {
    lv_obj_remove_flag(g_fuel_trend_btn, LV_OBJ_FLAG_HIDDEN);
  } else {
    lv_obj_add_flag(g_fuel_trend_btn, LV_OBJ_FLAG_HIDDEN);
  }
  if (g_trend) build_trend();
  fuel_tick();
}

// ------------------------------------------------------------ station map ---
// A tap on a station opens its sketch map: the roads, rivers and parks between your
// place and the station, drawn in by a pen, a dashed way from "you" to the pump, a
// scale bar and the prices. The app does the geography and sends pixel lines
// ("map" message); the display only draws them.
void (*ui_on_map_request)(const char* id, int w, int h) = nullptr;

namespace mappal {
constexpr uint32_t PAPER = 0x231D18;
constexpr uint32_t MINOR = 0x463B32;
constexpr uint32_t TERTIARY = 0x7A6C60;
constexpr uint32_t MAIN = 0xCDB596;
constexpr uint32_t MOTORWAY = 0xE8956A;
constexpr uint32_t RAIL = 0x8A7C70;
constexpr uint32_t WATER = 0x76A9D6;
constexpr uint32_t PARK = 0x6FA67C;
}  // namespace mappal

static lv_obj_t* g_station = nullptr;
static lv_obj_t* g_map_canvas = nullptr;
static lv_obj_t* g_map_overlay = nullptr;
static lv_obj_t* g_map_note = nullptr;  // "drawing the map..." or the error
static lv_draw_buf_t* g_map_buf = nullptr;
static lv_timer_t* g_map_pen = nullptr;
static lv_timer_t* g_station_timeout = nullptr;
static lv_timer_t* g_map_wait = nullptr;
static Station g_map_st;  // a copy: new prices must not swap the station under the finger
static int32_t g_map_w = 0, g_map_h = 0;
static char* g_map_lines = nullptr;
static size_t g_map_len = 0, g_map_pos = 0;
static int g_map_kind = 3;
static bool g_map_have_prev = false;
static lv_point_t g_map_prev;
static float g_rail_carry = 0;
static int g_map_points = 0, g_map_drawn = 0;
static bool g_map_ready = false;  // markers known
static lv_point_t g_map_home, g_map_spot;
static int32_t g_map_mpx = 0;  // metres per 100 px

static int map_digit(char c) {
  if (c >= 'A' && c <= 'Z') return c - 'A';
  if (c >= 'a' && c <= 'z') return c - 'a' + 26;
  if (c >= '0' && c <= '9') return c - '0' + 52;
  if (c == '-') return 62;
  if (c == '_') return 63;
  return 0;
}

static void map_style(int kind, uint32_t& color, int32_t& w, lv_opa_t& opa) {
  opa = LV_OPA_COVER;
  switch (kind) {
    case 0: color = mappal::MOTORWAY; w = 4; break;
    case 1: color = mappal::MAIN; w = 3; break;
    case 2: color = mappal::TERTIARY; w = 2; break;
    case 4: color = mappal::RAIL; w = 1; break;
    case 5: color = mappal::WATER; w = 2; opa = LV_OPA_80; break;
    case 6: color = mappal::PARK; w = 1; opa = LV_OPA_70; break;
    default: color = mappal::MINOR; w = 1; break;
  }
}

// One stroke of the pen. Rails get their sleepers, every 6 px across the line.
static void map_segment(lv_layer_t* layer, lv_point_t a, lv_point_t b) {
  uint32_t color;
  int32_t w;
  lv_opa_t opa;
  map_style(g_map_kind, color, w, opa);
  draw_line(layer, a, b, w, color, opa);
  if (g_map_kind == 4) {
    const float dx = b.x - a.x, dy = b.y - a.y, len = sqrtf(dx * dx + dy * dy);
    if (len < 0.5f) return;
    float t = 6.0f - g_rail_carry;
    for (; t <= len; t += 6.0f) {
      const float x = a.x + dx * t / len, y = a.y + dy * t / len, nx = -dy / len * 2.5f, ny = dx / len * 2.5f;
      draw_line(layer, pt(x - nx, y - ny), pt(x + nx, y + ny), 1, color, opa);
    }
    g_rail_carry = len - (t - 6.0f);
  }
}

// Draws the next `budget` points of the line string into the canvas.
static void map_pen_step(int budget) {
  if (!g_map_canvas || !g_map_lines) return;
  lv_layer_t layer;
  lv_canvas_init_layer(g_map_canvas, &layer);
  const char* s = g_map_lines;
  while (budget > 0 && g_map_pos < g_map_len) {
    const char c = s[g_map_pos];
    if (c == '.') {
      g_map_pos++;
      g_map_have_prev = false;
      continue;
    }
    if (!g_map_have_prev && c >= '0' && c <= '9' && (g_map_pos == 0 || s[g_map_pos - 1] == '.')) {
      g_map_kind = c - '0';
      g_rail_carry = 0;
      g_map_pos++;
      continue;
    }
    if (g_map_pos + 4 > g_map_len) {
      g_map_pos = g_map_len;
      break;
    }
    const lv_point_t p = {map_digit(s[g_map_pos]) * 64 + map_digit(s[g_map_pos + 1]) - 64,
                          map_digit(s[g_map_pos + 2]) * 64 + map_digit(s[g_map_pos + 3]) - 64};
    g_map_pos += 4;
    if (g_map_have_prev) map_segment(&layer, g_map_prev, p);
    g_map_prev = p;
    g_map_have_prev = true;
    g_map_drawn++;
    budget--;
  }
  lv_canvas_finish_layer(g_map_canvas, &layer);
  if (g_map_overlay) lv_obj_invalidate(g_map_overlay);
}

// Distance for the scale bar: a round number between about 40 and 90 px.
static void map_scale(int32_t& px, char* text, size_t n) {
  static const int steps[] = {50, 100, 200, 250, 500, 1000, 2000, 2500, 5000, 10000, 20000};
  int m = steps[0];
  for (int s : steps) {
    if ((int64_t)s * 100 / max<int32_t>(1, g_map_mpx) > 90) break;
    m = s;
  }
  px = (int32_t)((int64_t)m * 100 / max<int32_t>(1, g_map_mpx));
  if (m >= 1000) {
    if (m % 1000) {
      snprintf(text, n, "%d%c%d km", m / 1000, g_state.lang == Lang::De ? ',' : '.', (m % 1000) / 100);
    } else {
      snprintf(text, n, "%d km", m / 1000);
    }
  } else {
    snprintf(text, n, "%d m", m);
  }
}

// Little house for "you": walls, roof, door, drawn with the pen.
static void draw_house(lv_layer_t* layer, lv_point_t c, uint32_t color) {
  draw_disc(layer, c, 13, mappal::PAPER, LV_OPA_80);
  const lv_area_t walls = {c.x - 6, c.y - 2, c.x + 6, c.y + 8};
  draw_box(layer, walls, 1, pal::BG, LV_OPA_COVER, 2, color);
  draw_line(layer, {c.x - 9, c.y}, {c.x, c.y - 9}, 2, color, LV_OPA_COVER);
  draw_line(layer, {c.x, c.y - 9}, {c.x + 9, c.y}, 2, color, LV_OPA_COVER);
  draw_line(layer, {c.x, c.y + 3}, {c.x, c.y + 7}, 3, color, LV_OPA_COVER);
}

// A text on a small dark pill, kept inside `bounds`; placed above `at`, or below when
// there is no room. Returns its area.
static lv_area_t map_tag(lv_layer_t* layer, const lv_area_t& bounds, lv_point_t at, int32_t gap, const char* t,
                         uint32_t color) {
  const int32_t w = text_w(t, &rb_font_12) + 12, h = 18;
  int32_t x = max(bounds.x1 + 2, min(at.x - w / 2, bounds.x2 - 2 - w));
  int32_t y = at.y - gap - h;
  if (y < bounds.y1 + 2) y = at.y + gap;
  const lv_area_t r = {x, y, x + w - 1, y + h - 1};
  draw_box(layer, r, 6, pal::BG, LV_OPA_90, 1, pal::CARD_EDGE);
  draw_text(layer, {x + 6, y + 2, r.x2 - 4, r.y2}, t, &rb_font_12, color);
  return r;
}

static void map_overlay_draw_cb(lv_event_t* e) {
  if (!g_map_ready) return;
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  const lv_point_t home = {a.x1 + g_map_home.x, a.y1 + g_map_home.y};
  const lv_point_t spot = {a.x1 + g_map_spot.x, a.y1 + g_map_spot.y};
  const float progress = g_map_points ? min(1.0f, (float)g_map_drawn / g_map_points) : 1.0f;

  // the way there, dashed by hand, growing with the drawing
  {
    const float dx = spot.x - home.x, dy = spot.y - home.y, len = sqrtf(dx * dx + dy * dy) * progress;
    const float full = sqrtf(dx * dx + dy * dy);
    if (full > 1) {
      for (float t = 12; t < len - 10; t += 9) {
        const float t2 = min(t + 5, len - 10);
        draw_line(layer, pt(home.x + dx * t / full, home.y + dy * t / full),
                  pt(home.x + dx * t2 / full, home.y + dy * t2 / full), 2, pal::TEXT, LV_OPA_COVER);
      }
    }
  }

  // compass and scale, top right and bottom left
  const lv_point_t n = {a.x2 - 16, a.y1 + 22};
  draw_box(layer, {n.x - 11, n.y - 13, n.x + 11, n.y + 24}, 8, pal::BG, LV_OPA_70, 0, 0);
  draw_line(layer, {n.x, n.y + 8}, {n.x, n.y - 8}, 2, pal::MUTED, LV_OPA_COVER);
  draw_line(layer, {n.x - 4, n.y - 4}, {n.x, n.y - 9}, 2, pal::MUTED, LV_OPA_COVER);
  draw_line(layer, {n.x + 4, n.y - 4}, {n.x, n.y - 9}, 2, pal::MUTED, LV_OPA_COVER);
  draw_text(layer, {n.x - 10, n.y + 9, n.x + 10, n.y + 24}, "N", &rb_font_12, pal::MUTED, LV_OPA_COVER,
            LV_TEXT_ALIGN_CENTER);
  if (g_map_mpx > 0) {
    int32_t px;
    char t[16];
    map_scale(px, t, sizeof t);
    const int32_t x = a.x1 + 10, y = a.y2 - 10;
    const int32_t tw = text_w(t, &rb_font_12);
    draw_box(layer, {x - 4, y - 20, x + tw + 4, y - 5}, 5, pal::BG, LV_OPA_70, 0, 0);
    draw_line(layer, {x, y}, {x + px, y}, 5, pal::BG, LV_OPA_70);
    draw_line(layer, {x, y}, {x + px, y}, 2, pal::TEXT, LV_OPA_COVER);
    draw_line(layer, {x, y - 4}, {x, y + 1}, 2, pal::TEXT, LV_OPA_COVER);
    draw_line(layer, {x + px, y - 4}, {x + px, y + 1}, 2, pal::TEXT, LV_OPA_COVER);
    draw_text(layer, {x, y - 20, x + 80, y - 5}, t, &rb_font_12, pal::TEXT);
  }
  {
    const char* osm = "\xC2\xA9 OpenStreetMap";
    const int32_t ow = text_w(osm, &rb_font_12);
    draw_box(layer, {a.x2 - ow - 10, a.y2 - 16, a.x2 + 6, a.y2 + 6}, 6, pal::BG, LV_OPA_70, 0, 0);
    draw_text(layer, {a.x2 - ow - 5, a.y2 - 15, a.x2, a.y2}, osm, &rb_font_12, pal::MUTED);
  }

  // you, and the station ringed by hand with its name on a tag
  draw_house(layer, home, pal::TEXT);
  draw_disc(layer, spot, 7, pal::PEACH, LV_OPA_COVER);
  draw_disc(layer, spot, 3, pal::BG, LV_OPA_COVER);
  pen_loop(layer, spot, 13, 12, pal::PEACH, 2);
  const lv_area_t tag = map_tag(layer, a, spot, 16, g_map_st.name, pal::TEXT);
  // "you" beside the house, on the side away from the station
  const int32_t yw = text_w(tr(S_YOU), &rb_font_12) + 12;
  const int32_t away = spot.x >= home.x ? home.x - 16 - yw : home.x + 16;
  const int32_t toward = spot.x >= home.x ? home.x + 16 : home.x - 16 - yw;
  const lv_area_t spots[] = {{away, home.y - 9, away + yw - 1, home.y + 8},
                             {toward, home.y - 9, toward + yw - 1, home.y + 8},
                             {home.x - yw / 2, home.y - 34, home.x - yw / 2 + yw - 1, home.y - 17}};
  for (const lv_area_t& you : spots) {
    const bool overlap = you.x1 <= tag.x2 && tag.x1 <= you.x2 && you.y1 <= tag.y2 && tag.y1 <= you.y2;
    if (overlap || you.x1 <= a.x1 || you.x2 >= a.x2 || you.y1 <= a.y1 || you.y2 >= a.y2) continue;
    draw_box(layer, you, 6, pal::BG, LV_OPA_90, 1, pal::CARD_EDGE);
    draw_text(layer, {you.x1 + 6, you.y1 + 1, you.x2, you.y2}, tr(S_YOU), &rb_font_12, pal::MUTED);
    break;
  }
}

static void close_station() {
  if (!g_station) return;
  for (lv_timer_t** t : {&g_map_pen, &g_station_timeout, &g_map_wait}) {
    if (*t) {
      lv_timer_delete(*t);
      *t = nullptr;
    }
  }
  lv_obj_t* old = g_station;
  g_station = nullptr;
  g_map_canvas = nullptr;
  g_map_overlay = nullptr;
  g_map_note = nullptr;
  if (g_map_lines) {
    lv_free(g_map_lines);
    g_map_lines = nullptr;
  }
  g_map_ready = false;
  lv_screen_load_anim(g_fuel, LV_SCR_LOAD_ANIM_MOVE_RIGHT, 180, 0, false);
  lv_obj_delete_delayed(old, 250);  // the canvas frees its buffer when it goes
}

static void map_note(const char* text, uint32_t color) {
  if (!g_map_note) return;
  lv_label_set_text(g_map_note, text);
  lv_obj_set_style_text_color(g_map_note, C(color), 0);
  if (text[0]) {
    lv_obj_remove_flag(g_map_note, LV_OBJ_FLAG_HIDDEN);
  } else {
    lv_obj_add_flag(g_map_note, LV_OBJ_FLAG_HIDDEN);
  }
}

// One price with its fuel's dot, for the strip under the map.
static void station_price_draw_cb(lv_event_t* e) {
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  const FuelSort k = (FuelSort)(intptr_t)lv_event_get_user_data(e);
  const int cy = (a.y1 + a.y2) / 2;
  char name[16];
  fuel_name(k, name, sizeof name);
  draw_disc(layer, {a.x1 + 4, a.y1 + 8}, 4, fuel_color(k), LV_OPA_COVER);
  draw_text(layer, {a.x1 + 12, a.y1, a.x2, a.y1 + 15}, name, &rb_font_12, pal::MUTED);
  draw_price(layer, a.x1 + 1, cy + 8, st_price(g_map_st, k), &rb_font_16, &rb_font_12,
             g_map_st.open ? pal::TEXT : pal::MUTED, false);
}

static void open_station(int slot) {
  const FuelData& f = g_state.fuel;
  if (slot < 0 || slot >= f.count) return;
  g_map_st = f.st[g_fuel_order[slot]];
  if (g_station) close_station();

  lv_obj_t* scr = plain_screen();
  lv_obj_set_flex_flow(scr, LV_FLEX_FLOW_COLUMN);
  lv_obj_add_flag(scr, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_add_event_cb(scr, [](lv_event_t*) { close_station(); }, LV_EVENT_CLICKED, nullptr);

  // header: back, name, distance
  lv_obj_t* header = box(scr);
  lv_obj_set_size(header, LV_PCT(100), 44);
  lv_obj_set_style_pad_hor(header, 8, 0);
  lv_obj_set_flex_flow(header, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(header, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(header, 8, 0);
  icon_button(header, 40, 32, &rb_font_16, pal::TEXT, LV_SYMBOL_LEFT, [](lv_event_t*) { close_station(); });
  lv_obj_t* titles = box(header);
  lv_obj_set_flex_grow(titles, 1);
  lv_obj_set_height(titles, LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(titles, LV_FLEX_FLOW_COLUMN);
  lv_obj_t* title = label(titles, &rb_font_16, pal::TEXT, g_map_st.name);
  lv_obj_set_width(title, LV_PCT(100));
  lv_label_set_long_mode(title, LV_LABEL_LONG_DOT);
  lv_obj_t* street = label(titles, &rb_font_12, pal::MUTED, g_map_st.street);
  lv_obj_set_width(street, LV_PCT(100));
  lv_label_set_long_mode(street, LV_LABEL_LONG_DOT);
  char buf[64];
  const char sep = g_state.lang == Lang::De ? ',' : '.';
  snprintf(buf, sizeof buf, "%d%c%d km", g_map_st.dist / 10, sep, g_map_st.dist % 10);

  // the map: a canvas the pen draws into, markers on a layer above
  lv_obj_t* card = box(scr);
  lv_obj_set_width(card, LV_PCT(100));
  lv_obj_set_flex_grow(card, 1);
  lv_obj_set_style_pad_hor(card, 8, 0);
  lv_obj_t* frame = box(card);
  lv_obj_set_size(frame, LV_PCT(100), LV_PCT(100));
  lv_obj_set_style_radius(frame, 10, 0);
  lv_obj_set_style_clip_corner(frame, true, 0);
  lv_obj_set_style_bg_opa(frame, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(frame, C(mappal::PAPER), 0);
  lv_obj_set_style_border_width(frame, 1, 0);
  lv_obj_set_style_border_color(frame, C(pal::CARD_EDGE), 0);
  lv_obj_set_style_border_post(frame, true, 0);

  // under the map: street and state, both prices
  lv_obj_t* strip = box(scr);
  lv_obj_set_size(strip, LV_PCT(100), 42);
  lv_obj_set_style_pad_hor(strip, 12, 0);
  lv_obj_set_flex_flow(strip, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(strip, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(strip, 10, 0);
  lv_obj_t* where = box(strip);
  lv_obj_set_flex_grow(where, 1);
  lv_obj_set_height(where, LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(where, LV_FLEX_FLOW_COLUMN);
  label(where, &rb_font_16, pal::PEACH, buf);
  label(where, &rb_font_12, g_map_st.open ? pal::GREEN : pal::AMBER, tr(g_map_st.open ? S_OPEN : S_CLOSED));
  for (FuelSort k : {FuelSort::Petrol, FuelSort::Diesel}) {
    lv_obj_t* p = box(strip);
    lv_obj_set_size(p, 66, 36);
    lv_obj_add_event_cb(p, station_price_draw_cb, LV_EVENT_DRAW_MAIN, (void*)(intptr_t)k);
  }

  lv_obj_update_layout(scr);
  g_map_w = lv_obj_get_content_width(frame);
  g_map_h = lv_obj_get_content_height(frame);
  g_map_buf = lv_draw_buf_create(g_map_w, g_map_h, LV_COLOR_FORMAT_RGB565, LV_STRIDE_AUTO);
  if (g_map_buf) {
    g_map_canvas = lv_canvas_create(frame);
    lv_canvas_set_draw_buf(g_map_canvas, g_map_buf);
    lv_canvas_fill_bg(g_map_canvas, C(mappal::PAPER), LV_OPA_COVER);
    lv_obj_add_event_cb(
        g_map_canvas,
        [](lv_event_t* e) {
          lv_draw_buf_t* b = (lv_draw_buf_t*)lv_event_get_user_data(e);
          if (b == g_map_buf) g_map_buf = nullptr;
          lv_draw_buf_destroy(b);
        },
        LV_EVENT_DELETE, g_map_buf);
  }
  g_map_overlay = box(frame);
  lv_obj_add_flag(g_map_overlay, LV_OBJ_FLAG_FLOATING);
  lv_obj_set_size(g_map_overlay, g_map_w, g_map_h);
  lv_obj_set_pos(g_map_overlay, 0, 0);
  lv_obj_add_event_cb(g_map_overlay, map_overlay_draw_cb, LV_EVENT_DRAW_MAIN, nullptr);
  g_map_note = label(frame, &rb_font_14, pal::MUTED, tr(S_MAP_DRAWING));
  lv_obj_set_width(g_map_note, LV_PCT(90));
  lv_label_set_long_mode(g_map_note, LV_LABEL_LONG_WRAP);
  lv_obj_set_style_text_align(g_map_note, LV_TEXT_ALIGN_CENTER, 0);
  lv_obj_center(g_map_note);

  g_station = scr;
  lv_screen_load_anim(scr, LV_SCR_LOAD_ANIM_MOVE_LEFT, 180, 0, false);

  g_map_ready = false;
  if (!g_map_buf || !g_map_st.id[0] || !ui_on_map_request) {
    map_note(tr(S_MAP_NONE), pal::MUTED);
  } else {
    ui_on_map_request(g_map_st.id, g_map_w, g_map_h);
    g_map_wait = lv_timer_create(
        [](lv_timer_t*) {
          g_map_wait = nullptr;
          if (!g_map_ready) map_note(tr(S_MAP_NONE), pal::MUTED);
        },
        15000, nullptr);
    lv_timer_set_repeat_count(g_map_wait, 1);
  }
  g_station_timeout = lv_timer_create([](lv_timer_t*) { close_station(); }, 60000, nullptr);
  lv_timer_set_repeat_count(g_station_timeout, 1);
  lv_timer_set_auto_delete(g_station_timeout, false);
}

void ui_on_map(const MapAnswer& m) {
  if (!g_station || strcmp(m.id, g_map_st.id) != 0) return;
  if (g_map_wait) {
    lv_timer_delete(g_map_wait);
    g_map_wait = nullptr;
  }
  if (m.err && m.err[0]) {
    map_note(m.err, pal::AMBER);
    return;
  }
  const size_t len = m.lines ? strlen(m.lines) : 0;
  if (g_map_lines) lv_free(g_map_lines);
  g_map_lines = (char*)lv_malloc(len + 1);
  if (!g_map_lines) {
    map_note(tr(S_MAP_NONE), pal::MUTED);
    return;
  }
  memcpy(g_map_lines, m.lines ? m.lines : "", len + 1);
  g_map_len = len;
  g_map_pos = 0;
  g_map_have_prev = false;
  g_map_drawn = 0;
  g_map_points = 0;
  for (size_t i = 0; i < len;) {
    if (g_map_lines[i] == '.' || (g_map_lines[i] >= '0' && g_map_lines[i] <= '9' && (i == 0 || g_map_lines[i - 1] == '.'))) {
      i++;
    } else {
      g_map_points++;
      i += 4;
    }
  }
  g_map_home = {m.hx, m.hy};
  g_map_spot = {m.sx, m.sy};
  g_map_mpx = m.mpx;
  g_map_ready = true;
  map_note("", pal::MUTED);
  if (g_map_canvas) lv_canvas_fill_bg(g_map_canvas, C(mappal::PAPER), LV_OPA_COVER);
  // the pen: about one second from the first stroke to the last
  if (g_map_pen) lv_timer_delete(g_map_pen);
  g_map_pen = lv_timer_create(
      [](lv_timer_t* t) {
        map_pen_step(max(30, g_map_points / 24));
        if (g_map_pos >= g_map_len) {
          g_map_drawn = g_map_points;
          lv_obj_invalidate(g_map_overlay);
          lv_timer_delete(t);
          g_map_pen = nullptr;
        }
      },
      40, nullptr);
  lv_obj_invalidate(g_map_overlay);
}

// ------------------------------------------------------------------- time ---
// Time tracking. The customer card says who the time is for (tap it to pick another),
// the big round button starts and stops the timer. The app keeps the records; the
// display only counts the running timer between messages.
void (*ui_on_time_action)(bool start, const char* customer) = nullptr;

// The customer icons, shared with the desktop app (one icon per line, see the file).
static const char* const TIME_ICONS =
#include "time_icons.inc"
    ;
static constexpr int MAX_ICONS = 32;
static const char* g_icon_cmds[MAX_ICONS];
static int g_icon_count = 0;

static void icons_init() {
  const char* p = TIME_ICONS;
  while (*p && g_icon_count < MAX_ICONS) {
    while (*p == '\n' || *p == '\r' || *p == ' ') p++;
    if (!*p) break;
    const char* eol = strchr(p, '\n');
    if (!eol) eol = p + strlen(p);
    if (*p != '#') {
      const char* colon = (const char*)memchr(p, ':', eol - p);
      if (colon) g_icon_cmds[g_icon_count++] = colon + 1;
    }
    p = eol;
  }
}

static void ring(lv_layer_t* layer, lv_point_t c, int32_t r, int32_t w, uint32_t color, lv_opa_t opa) {
  lv_draw_arc_dsc_t a;
  lv_draw_arc_dsc_init(&a);
  a.center = c;
  a.radius = r;
  a.width = w;
  a.start_angle = 0;
  a.end_angle = 360;
  a.color = C(color);
  a.opa = opa;
  lv_draw_arc(layer, &a);
}

// Hatching inside a circle: the same slanted strokes as hatch(), cut at the edge.
static void hatch_disc(lv_layer_t* layer, lv_point_t c, int32_t r, uint32_t color, lv_opa_t opa) {
  if (r < 2) return;
  const float s2 = 1.41421356f;
  const int32_t k0 = c.x + c.y;
  for (int32_t k = k0 - (int32_t)(r * s2) + 2; k < k0 + (int32_t)(r * s2); k += 5) {
    const float off = (k - k0) / 2.0f;  // the stroke's point nearest the centre is c + (off, off)
    const float d2 = (float)r * r - 2 * off * off;
    if (d2 <= 1) continue;
    const float h = sqrtf(d2) / s2;
    draw_line(layer, pt(c.x + off - h, c.y + off + h), pt(c.x + off + h, c.y + off - h), 1, color, opa);
  }
}

// Hatching inside a closed shape: each stroke runs between the shape's edges.
static void hatch_poly(lv_layer_t* layer, const lv_point_t* p, int n, uint32_t color, lv_opa_t opa) {
  int32_t lo = INT32_MAX, hi = INT32_MIN;
  for (int i = 0; i < n; i++) {
    lo = min<int32_t>(lo, p[i].x + p[i].y);
    hi = max<int32_t>(hi, p[i].x + p[i].y);
  }
  for (int32_t k = lo + 3; k < hi; k += 5) {
    float xs[16];
    int m = 0;
    for (int i = 0; i < n && m < 16; i++) {
      const lv_point_t a = p[i], b = p[(i + 1) % n];
      const float fa = a.x + a.y - k + 0.25f, fb = b.x + b.y - k + 0.25f;
      if ((fa < 0) == (fb < 0)) continue;
      xs[m++] = a.x + (b.x - a.x) * fa / (fa - fb);
    }
    std::sort(xs, xs + m);
    for (int i = 0; i + 1 < m; i += 2) {
      if (xs[i + 1] - xs[i] < 1.5f) continue;
      draw_line(layer, pt(xs[i] + 0.7f, k - xs[i] - 0.7f), pt(xs[i + 1] - 0.7f, k - xs[i + 1] + 0.7f), 1, color, opa);
    }
  }
}

// A light wash under a shape: triangles from its middle (fine for the icons' shapes).
static void tint_poly(lv_layer_t* layer, const lv_point_t* p, int n, uint32_t color, lv_opa_t opa) {
  float cx = 0, cy = 0;
  for (int i = 0; i < n; i++) {
    cx += p[i].x;
    cy += p[i].y;
  }
  cx /= n;
  cy /= n;
  lv_draw_triangle_dsc_t d;
  lv_draw_triangle_dsc_init(&d);
  d.bg_color = C(color);
  d.bg_opa = opa;
  for (int i = 0; i < n; i++) {
    const lv_point_t a = p[i], b = p[(i + 1) % n];
    d.p[0].x = (lv_value_precise_t)cx;
    d.p[0].y = (lv_value_precise_t)cy;
    d.p[1].x = a.x;
    d.p[1].y = a.y;
    d.p[2].x = b.x;
    d.p[2].y = b.y;
    lv_draw_triangle(layer, &d);
  }
}

// A customer icon (see time_icons.inc) drawn with a pen into `box_a`.
static void draw_cust_icon(lv_layer_t* layer, const lv_area_t& box_a, int idx, uint32_t color, uint32_t bg) {
  if (g_icon_count == 0) return;
  if (idx < 0 || idx >= g_icon_count) idx = 0;
  const float s = (float)min(lv_area_get_width(&box_a), lv_area_get_height(&box_a));
  const lv_point_t mid = area_center(box_a);
  const float ox = mid.x - s / 2, oy = mid.y - s / 2;
  auto P = [&](int x, int y) { return pt(ox + x * s / 100.0f, oy + y * s / 100.0f); };
  auto R = [&](int r) { return (int32_t)lroundf(r * s / 100.0f); };
  const int32_t lw = max<int32_t>(2, lroundf(s / 16));
  const int32_t rad = max<int32_t>(2, lroundf(s / 12));
  const uint32_t bright = lv_color_to_u32(lv_color_lighten(C(color), LV_OPA_50)) & 0xFFFFFF;
  const char* q = g_icon_cmds[idx];
  while (*q && *q != '\n') {
    while (*q == ' ') q++;
    if (!*q || *q == '\n') break;
    const char op = *q++;
    int v[40];
    int n = 0;
    while (n < 40) {
      char* end;
      const long x = strtol(q, &end, 10);
      if (end == q) break;
      v[n++] = (int)x;
      q = end;
      if (*q != ',') break;
      q++;
    }
    while (*q && *q != ' ' && *q != '\n') q++;
    switch (op) {
      case 'L':
      case 'T':
        for (int i = 0; i + 3 < n; i += 2) {
          draw_line(layer, P(v[i], v[i + 1]), P(v[i + 2], v[i + 3]), op == 'T' ? lw * 2 : lw, color, LV_OPA_COVER);
        }
        break;
      case 'P': {
        lv_point_t pts[20];
        const int m = min(n / 2, 20);
        if (m < 3) break;
        for (int i = 0; i < m; i++) pts[i] = P(v[2 * i], v[2 * i + 1]);
        tint_poly(layer, pts, m, color, LV_OPA_20);
        hatch_poly(layer, pts, m, color, LV_OPA_60);
        for (int i = 0; i < m; i++) draw_line(layer, pts[i], pts[(i + 1) % m], lw, color, LV_OPA_COVER);
        break;
      }
      case 'F':
      case 'W': {
        if (n < 4) break;
        const lv_point_t a = P(v[0], v[1]), b = P(v[2], v[3]);
        const lv_area_t bx = {a.x, a.y, b.x, b.y};
        if (op == 'W') {
          draw_box(layer, bx, max<int32_t>(1, rad / 2), bg, LV_OPA_COVER, max<int32_t>(1, lw - 1), color);
          break;
        }
        draw_box(layer, bx, rad, color, LV_OPA_20, 0, 0);
        hatch(layer, {bx.x1 + lw, bx.y1 + lw, bx.x2 - lw, bx.y2 - lw}, color, LV_OPA_60);
        draw_box(layer, bx, rad, color, LV_OPA_TRANSP, lw, color);
        draw_line(layer, {bx.x1 + rad, bx.y1 + lw / 2}, {bx.x2 - rad, bx.y1 + lw / 2}, lw, bright, LV_OPA_COVER);
        break;
      }
      case 'O':
      case 'B':
      case 'C':
      case 'D': {
        if (n < 3) break;
        const lv_point_t c = P(v[0], v[1]);
        const int32_t r = max<int32_t>(2, R(v[2]));
        if (op == 'D') {
          draw_disc(layer, c, r, color, LV_OPA_COVER);
        } else if (op == 'B') {
          draw_disc(layer, c, r, bg, LV_OPA_COVER);
          ring(layer, c, r + lw / 2, lw, color, LV_OPA_COVER);
        } else {
          if (op == 'O') {
            draw_disc(layer, c, r, color, LV_OPA_20);
            hatch_disc(layer, c, r - lw, color, LV_OPA_60);
          }
          ring(layer, c, r + lw / 2, lw, color, LV_OPA_COVER);
        }
        break;
      }
      case 'A': {
        if (n < 5) break;
        lv_draw_arc_dsc_t a;
        lv_draw_arc_dsc_init(&a);
        a.center = P(v[0], v[1]);
        a.radius = R(v[2]) + lw / 2;
        a.width = lw;
        a.start_angle = v[4] - v[3] >= 360 ? 0 : v[3] % 360;
        a.end_angle = v[4] - v[3] >= 360 ? 360 : v[4] % 360;
        a.color = C(color);
        a.rounded = 1;
        lv_draw_arc(layer, &a);
        break;
      }
      default:
        break;
    }
  }
}

// The Time app's logo: a stopwatch drawn with a pen, hatched rim, a clean face with
// marks, the hand at `hand_deg` (clockwise from 12) and the crown on top.
static void draw_stopwatch(lv_layer_t* layer, const lv_area_t& box_a, uint32_t color, uint32_t bg, int hand_deg = 60) {
  const float s = (float)min(lv_area_get_width(&box_a), lv_area_get_height(&box_a));
  const lv_point_t mid = area_center(box_a);
  const float ox = mid.x - s / 2, oy = mid.y - s / 2;
  auto P = [&](float x, float y) { return pt(ox + x * s, oy + y * s); };
  const int32_t lw = max<int32_t>(2, lroundf(s / 16));
  const lv_point_t c = P(0.5f, 0.57f);
  const int32_t r = lroundf(s * 0.36f);
  // crown and side button
  draw_line(layer, P(0.5f, 0.21f), P(0.5f, 0.13f), lw, color, LV_OPA_COVER);
  draw_line(layer, P(0.40f, 0.10f), P(0.60f, 0.10f), lw + 1, color, LV_OPA_COVER);
  draw_line(layer, polar(c, r + lw, 315), polar(c, r + lw + lroundf(s * 0.07f), 315), lw + 1, color, LV_OPA_COVER);
  // body: hatched rim, clean face
  draw_disc(layer, c, r, color, LV_OPA_20);
  hatch_disc(layer, c, r - lw, color, LV_OPA_60);
  const int32_t face = lroundf(r * 0.74f);
  draw_disc(layer, c, face, bg, LV_OPA_COVER);
  ring(layer, c, r + lw / 2, lw, color, LV_OPA_COVER);
  ring(layer, c, face, max<int32_t>(1, lw - 1), color, LV_OPA_COVER);
  for (int i = 0; i < 12; i += 3) {
    draw_line(layer, polar(c, face - 2, i * 30 + 270), polar(c, face - 2 - max<int32_t>(2, face / 4), i * 30 + 270), 1,
              color, LV_OPA_COVER);
  }
  draw_line(layer, c, polar(c, face - lw - 1, (hand_deg + 270) % 360), lw, color, LV_OPA_COVER);
  draw_disc(layer, c, lw, color, LV_OPA_COVER);
}

static lv_obj_t* g_time = nullptr;
static lv_obj_t* g_time_sub;
static lv_obj_t* g_time_clock;
static lv_obj_t* g_time_icon;
static lv_obj_t* g_time_name;
static lv_obj_t* g_time_today;
static lv_obj_t* g_time_open;
static lv_obj_t* g_time_bill;
static lv_obj_t* g_time_btn;
static lv_obj_t* g_time_empty;
static lv_obj_t* g_time_link_dot;
static lv_obj_t* g_time_status;
static lv_obj_t* g_time_toast;
static lv_obj_t* g_picker = nullptr;
static lv_timer_t* g_picker_timeout = nullptr;
static char g_sel_id[16] = "";       // the customer picked on the display, empty = follow the app
static uint32_t g_no_app_until = 0;  // tick until which the footer says the app is missing

static int time_find(const char* id) {
  if (!id[0]) return -1;
  for (int i = 0; i < g_state.time.count; i++) {
    if (!strcmp(g_state.time.c[i].id, id)) return i;
  }
  return -1;
}

// The customer the screen is about: picked here, else the running one, else the last one.
static int time_selected() {
  const TimeData& t = g_state.time;
  if (t.count == 0) return -1;
  int i = time_find(g_sel_id);
  if (i < 0) i = time_find(t.run_id);
  if (i < 0) i = time_find(t.last);
  return i < 0 ? 0 : i;
}

static bool time_running(int i) {
  const TimeData& t = g_state.time;
  return i >= 0 && t.run_id[0] && !strcmp(t.c[i].id, t.run_id);
}

static int64_t time_elapsed() {
  const TimeData& t = g_state.time;
  if (!t.run_id[0] || !g_state.clock_valid) return 0;
  return max<int64_t>(0, now_unix() - t.run_start);
}

static int64_t local_midnight(int64_t t) {
  const int64_t local = t + g_state.tz_offset;
  return t - (((local % 86400) + 86400) % 86400);
}

static int64_t running_today() {
  if (!time_elapsed()) return 0;
  const int64_t now = now_unix();
  return max<int64_t>(0, now - max<int64_t>(g_state.time.run_start, local_midnight(now)));
}

static int64_t cust_open(int i) { return g_state.time.c[i].open + (time_running(i) ? time_elapsed() : 0); }
static int64_t cust_today(int i) { return g_state.time.c[i].today + (time_running(i) ? running_today() : 0); }

// "2:05 h"
static void fmt_hm(int64_t secs, char* out, size_t n) {
  const int64_t m = max<int64_t>(0, secs) / 60;
  snprintf(out, n, "%d:%02d h", (int)(m / 60), (int)(m % 60));
}

// "1:02:03"
static void fmt_hms(int64_t secs, char* out, size_t n) {
  secs = max<int64_t>(0, secs);
  snprintf(out, n, "%d:%02d:%02d", (int)(secs / 3600), (int)(secs / 60 % 60), (int)(secs % 60));
}

// "12.12." or "Dec 12" for a unix time, in local time.
static void fmt_date(int64_t t, char* out, size_t n) {
  const int64_t local = t + g_state.tz_offset;
  int64_t days = local / 86400;
  if (local % 86400 < 0) days--;
  // days since 1970 to a civil date (H. Hinnant)
  days += 719468;
  const int64_t era = (days >= 0 ? days : days - 146096) / 146097;
  const unsigned doe = (unsigned)(days - era * 146097);
  const unsigned yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
  const unsigned doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  const unsigned mp = (5 * doy + 2) / 153;
  const unsigned d = doy - (153 * mp + 2) / 5 + 1;
  const unsigned m = mp < 10 ? mp + 3 : mp - 9;
  static const char* const MON[12] = {"Jan", "Feb", "Mar", "Apr", "May", "Jun",
                                      "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"};
  if (g_state.lang == Lang::De) {
    snprintf(out, n, "%02u.%02u.", d, m);
  } else {
    snprintf(out, n, "%s %u", MON[(m - 1) % 12], d);
  }
}

// The running timer goes into the totals (the app answers with the same a moment later).
static void time_fold_running() {
  TimeData& t = g_state.time;
  const int i = time_find(t.run_id);
  if (i >= 0) {
    t.c[i].open += (int32_t)time_elapsed();
    t.c[i].today += (int32_t)running_today();
  }
  t.run_id[0] = 0;
  t.run_start = 0;
}

static void cust_icon_draw_cb(lv_event_t* e) {
  lv_obj_t* o = (lv_obj_t*)lv_event_get_target(e);
  const int idx = (int)(intptr_t)lv_obj_get_user_data(o);
  if (idx < 0) return;
  lv_area_t a;
  lv_obj_get_coords(o, &a);
  const int32_t k = lv_area_get_width(&a) / 6;
  draw_cust_icon(lv_event_get_layer(e), {a.x1 + k, a.y1 + k, a.x2 - k, a.y2 - k}, idx, pal::PEACH, 0x2E2219);
}

// A customer's icon on the warm square of the launcher tiles. User data: the icon number.
static lv_obj_t* cust_icon(lv_obj_t* parent, int size, int idx) {
  lv_obj_t* icon = box(parent);
  lv_obj_set_size(icon, size, size);
  lv_obj_set_style_radius(icon, size / 4, 0);
  lv_obj_set_style_bg_opa(icon, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(icon, C(0x4A3426), 0);
  lv_obj_set_style_bg_grad_color(icon, C(0x2A1F18), 0);
  lv_obj_set_style_bg_grad_dir(icon, LV_GRAD_DIR_VER, 0);
  lv_obj_set_style_border_width(icon, 1, 0);
  lv_obj_set_style_border_color(icon, C(0x5A4232), 0);
  lv_obj_set_user_data(icon, (void*)(intptr_t)idx);
  lv_obj_add_event_cb(icon, cust_icon_draw_cb, LV_EVENT_DRAW_MAIN_END, nullptr);
  return icon;
}

// The big button: a hatched dial around the middle. Idle it shows a drawn play
// triangle; running, a hand sweeps the band once a minute and the time counts up.
static void time_btn_draw_cb(lv_event_t* e) {
  lv_obj_t* obj = (lv_obj_t*)lv_event_get_target(e);
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t a;
  lv_obj_get_coords(obj, &a);
  const lv_point_t c = area_center(a);
  const int32_t R = lv_area_get_width(&a) / 2;
  const int sel = time_selected();
  if (sel < 0) return;
  const bool run = time_running(sel);
  const uint32_t col = run ? pal::GREEN : pal::PEACH;
  const uint32_t bright = lv_color_to_u32(lv_color_lighten(C(col), LV_OPA_40)) & 0xFFFFFF;
  const int32_t r = R - 7;  // outer edge of the band
  const int32_t bw = max<int32_t>(9, R / 6);
  const int64_t el = run ? time_elapsed() : 0;
  const int32_t sweep = run ? (int32_t)(el % 60) * 6 : 360;

  // band: a light wash with pen hatching, strong where the hand has been
  ring(layer, c, r, bw, col, LV_OPA_20);
  for (int32_t deg = 0; deg < 360; deg += 7) {
    const bool done = !run || ((deg + 90) % 360) <= sweep;
    draw_line(layer, polar(c, r - 2, deg + 4), polar(c, r - bw + 2, deg), 1, col, done ? LV_OPA_80 : LV_OPA_30);
  }
  ring(layer, c, r, 2, bright, LV_OPA_COVER);
  ring(layer, c, r - bw + 2, 2, col, run ? LV_OPA_COVER : LV_OPA_70);
  if (run) {
    // marks every 5 seconds, the sweep so far and a knob at its end
    for (int i = 0; i < 12; i++) {
      draw_line(layer, polar(c, r - bw - 3, i * 30), polar(c, r - bw - (i % 3 ? 6 : 9), i * 30), i % 3 ? 1 : 2,
                pal::MUTED, LV_OPA_COVER);
    }
    if (sweep > 2) draw_arc(layer, c, r, bw, 270, 270 + sweep, col, LV_OPA_70, false);
    const lv_point_t knob = polar(c, r - bw / 2, (270 + sweep) % 360);
    draw_disc(layer, knob, bw / 2 + 4, col, LV_OPA_30);
    draw_disc(layer, knob, bw / 2 + 1, col, LV_OPA_COVER);
    draw_disc(layer, knob, 2, pal::TEXT, LV_OPA_COVER);

    char t[16];
    fmt_hms(el, t, sizeof t);
    const lv_font_t* big = R >= 66 ? &rb_font_28 : &rb_font_20;
    const int32_t hb = lv_font_get_line_height(big);
    draw_text(layer, {a.x1, c.y - hb / 2 - 8, a.x2, c.y + hb / 2 - 8}, t, big, pal::TEXT, LV_OPA_COVER,
              LV_TEXT_ALIGN_CENTER);
    // stop: a small square drawn with a pen, then the word
    const int32_t y = c.y + hb / 2 + 2;
    const int32_t tw = text_w(tr(S_STOP), &rb_font_14);
    const int32_t x = c.x - (tw + 16) / 2;
    draw_box(layer, {x, y + 4, x + 9, y + 13}, 2, pal::RED, LV_OPA_40, 2, pal::RED);
    draw_text(layer, {x + 16, y, x + 16 + tw + 2, y + 18}, tr(S_STOP), &rb_font_14, pal::MUTED);
  } else {
    // play: a hatched triangle with a pen outline, a little right of centre
    const int32_t h = R * 30 / 100;
    const lv_point_t tri[3] = {
        {c.x - h * 6 / 10, c.y - h - 6}, {c.x + h * 9 / 10, c.y - 6}, {c.x - h * 6 / 10, c.y + h - 6}};
    tint_poly(layer, tri, 3, col, LV_OPA_30);
    hatch_poly(layer, tri, 3, col, LV_OPA_70);
    for (int i = 0; i < 3; i++) draw_line(layer, tri[i], tri[(i + 1) % 3], 3, col, LV_OPA_COVER);
    draw_text(layer, {a.x1, c.y + h + 2, a.x2, c.y + h + 22}, tr(S_START), &rb_font_16, pal::TEXT, LV_OPA_COVER,
              LV_TEXT_ALIGN_CENTER);
  }
}

static void time_tick();

// "+0:42 h" floats up from the button when a time was recorded.
static int32_t g_toast_y = 0;
static void time_toast(int64_t secs) {
  char t[24], hm[16];
  if (secs < 60) {
    snprintf(hm, sizeof hm, "%d s", (int)secs);
  } else {
    fmt_hm(secs, hm, sizeof hm);
  }
  snprintf(t, sizeof t, "+%s", hm);
  lv_label_set_text(g_time_toast, t);
  lv_obj_remove_flag(g_time_toast, LV_OBJ_FLAG_HIDDEN);
  lv_obj_update_layout(g_time);
  lv_area_t b;
  lv_obj_get_coords(g_time_btn, &b);
  g_toast_y = b.y1 + lv_area_get_height(&b) / 2 - 12;
  lv_obj_set_pos(g_time_toast, (b.x1 + b.x2) / 2 - lv_obj_get_width(g_time_toast) / 2, g_toast_y);
  lv_anim_t an;
  lv_anim_init(&an);
  lv_anim_set_var(&an, g_time_toast);
  lv_anim_set_values(&an, 0, 100);
  lv_anim_set_duration(&an, 1600);
  lv_anim_set_path_cb(&an, lv_anim_path_ease_out);
  lv_anim_set_exec_cb(&an, [](void* o, int32_t v) {
    lv_obj_set_y((lv_obj_t*)o, g_toast_y - v * 44 / 100);
    lv_obj_set_style_opa((lv_obj_t*)o, v < 60 ? LV_OPA_COVER : (lv_opa_t)(255 - (v - 60) * 255 / 40), 0);
  });
  lv_anim_set_completed_cb(&an, [](lv_anim_t* x) { lv_obj_add_flag((lv_obj_t*)x->var, LV_OBJ_FLAG_HIDDEN); });
  lv_anim_start(&an);
}

static void time_btn_clicked_cb(lv_event_t*) {
  const int sel = time_selected();
  if (sel < 0) return;
  if (g_link != LinkState::Connected || !ui_on_time_action) {
    // Nobody to write the time down: say so rather than count into the void.
    g_no_app_until = lv_tick_get() + 3000;
    time_tick();
    return;
  }
  TimeData& t = g_state.time;
  snprintf(g_sel_id, sizeof g_sel_id, "%s", t.c[sel].id);
  if (time_running(sel)) {
    const int64_t el = time_elapsed();
    time_fold_running();
    ui_on_time_action(false, "");
    if (el >= 5) time_toast(el);
  } else {
    time_fold_running();
    snprintf(t.run_id, sizeof t.run_id, "%s", t.c[sel].id);
    snprintf(t.last, sizeof t.last, "%s", t.c[sel].id);
    t.run_start = now_unix();
    ui_on_time_action(true, t.c[sel].id);
  }
  ui_on_time();
}

static void open_picker();

static void stopwatch_logo_draw_cb(lv_event_t* e) {
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  draw_stopwatch(lv_event_get_layer(e), a, pal::PEACH, pal::BG, (int)(intptr_t)lv_event_get_user_data(e));
}

static void build_time() {
  g_time = lv_obj_create(nullptr);
  lv_obj_remove_style_all(g_time);
  lv_obj_set_style_bg_opa(g_time, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(g_time, C(pal::BG), 0);
  lv_obj_set_flex_flow(g_time, LV_FLEX_FLOW_COLUMN);
  lv_obj_remove_flag(g_time, LV_OBJ_FLAG_SCROLLABLE);

  // header: logo, title and today's total, clock
  lv_obj_t* header = box(g_time);
  lv_obj_set_size(header, LV_PCT(100), HEADER_H);
  lv_obj_set_style_pad_hor(header, 10, 0);
  lv_obj_set_flex_flow(header, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(header, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(header, 8, 0);
  lv_obj_t* logo = box(header);
  lv_obj_set_size(logo, 30, 30);
  lv_obj_add_event_cb(logo, stopwatch_logo_draw_cb, LV_EVENT_DRAW_MAIN, (void*)(intptr_t)60);
  lv_obj_t* titles = box(header);
  lv_obj_set_flex_grow(titles, 1);
  lv_obj_set_height(titles, LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(titles, LV_FLEX_FLOW_COLUMN);
  label(titles, &rb_font_14, pal::TEXT, tr(S_APP_TIME));
  g_time_sub = label(titles, &rb_font_12, pal::MUTED);
  lv_obj_set_width(g_time_sub, LV_PCT(100));
  lv_label_set_long_mode(g_time_sub, LV_LABEL_LONG_DOT);
  g_time_clock = label(header, &rb_font_20, pal::TEXT, "--:--");

  // body: the customer card and the big button, side by side or stacked
  lv_obj_t* body = box(g_time);
  lv_obj_set_width(body, LV_PCT(100));
  lv_obj_set_flex_grow(body, 1);
  lv_obj_set_style_pad_hor(body, 8, 0);
  lv_obj_set_style_pad_ver(body, g_landscape ? 6 : 4, 0);
  lv_obj_set_style_pad_gap(body, 8, 0);
  lv_obj_set_flex_flow(body, g_landscape ? LV_FLEX_FLOW_ROW : LV_FLEX_FLOW_COLUMN);
  lv_obj_set_flex_align(body, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);

  const int btn = g_landscape ? 146 : 150;
  lv_obj_t* card = lv_obj_create(body);
  lv_obj_remove_style_all(card);
  lv_obj_remove_flag(card, LV_OBJ_FLAG_SCROLLABLE);
  lv_obj_add_flag(card, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_style_bg_opa(card, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(card, C(pal::CARD), 0);
  lv_obj_set_style_bg_color(card, C(0x30271F), LV_STATE_PRESSED);
  lv_obj_set_style_border_width(card, 1, 0);
  lv_obj_set_style_border_color(card, C(pal::CARD_EDGE), 0);
  lv_obj_set_style_radius(card, 14, 0);
  lv_obj_set_style_pad_all(card, 8, 0);
  lv_obj_set_style_pad_gap(card, g_landscape ? 2 : 10, 0);
  lv_obj_add_event_cb(card, [](lv_event_t*) { open_picker(); }, LV_EVENT_CLICKED, nullptr);
  if (g_landscape) {
    lv_obj_set_flex_grow(card, 1);
    lv_obj_set_height(card, LV_PCT(100));
    lv_obj_set_flex_flow(card, LV_FLEX_FLOW_COLUMN);
  } else {
    lv_obj_set_size(card, LV_PCT(100), 80);
    lv_obj_set_flex_flow(card, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(card, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  }
  // icon, and a chevron that says "tap to switch"
  lv_obj_t* top = box(card);
  lv_obj_set_size(top, g_landscape ? LV_PCT(100) : LV_SIZE_CONTENT, LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(top, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(top, LV_FLEX_ALIGN_SPACE_BETWEEN, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_START);
  g_time_icon = cust_icon(top, g_landscape ? 42 : 52, -1);
  lv_obj_t* text = card;
  if (!g_landscape) {
    text = box(card);
    lv_obj_set_flex_grow(text, 1);
    lv_obj_set_height(text, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(text, LV_FLEX_FLOW_COLUMN);
    lv_obj_set_style_pad_row(text, 1, 0);
  }
  g_time_name = label(text, &rb_font_16, pal::TEXT);
  lv_obj_set_width(g_time_name, LV_PCT(100));
  lv_label_set_long_mode(g_time_name, LV_LABEL_LONG_DOT);
  if (g_landscape) lv_obj_set_style_margin_top(g_time_name, 4, 0);
  g_time_today = label(text, &rb_font_12, pal::MUTED);
  g_time_open = label(text, &rb_font_12, pal::TEXT);
  g_time_bill = label(text, &rb_font_12, pal::FAINT);
  for (lv_obj_t* l : {g_time_today, g_time_open, g_time_bill}) {
    lv_obj_set_width(l, LV_PCT(100));
    lv_label_set_long_mode(l, LV_LABEL_LONG_DOT);
  }
  label(g_landscape ? top : card, &rb_font_14, pal::FAINT, LV_SYMBOL_RIGHT);

  lv_obj_t* holder = box(body);
  if (g_landscape) {
    lv_obj_set_size(holder, btn, btn);
  } else {
    lv_obj_set_width(holder, LV_PCT(100));
    lv_obj_set_flex_grow(holder, 1);
  }
  g_time_btn = lv_obj_create(holder);
  lv_obj_remove_style_all(g_time_btn);
  lv_obj_remove_flag(g_time_btn, LV_OBJ_FLAG_SCROLLABLE);
  lv_obj_add_flag(g_time_btn, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_size(g_time_btn, btn, btn);
  lv_obj_center(g_time_btn);
  lv_obj_set_style_radius(g_time_btn, LV_RADIUS_CIRCLE, 0);
  lv_obj_set_style_bg_opa(g_time_btn, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(g_time_btn, C(pal::CARD), 0);
  lv_obj_set_style_bg_color(g_time_btn, C(0x3A2C22), LV_STATE_PRESSED);
  lv_obj_set_style_border_width(g_time_btn, 1, 0);
  lv_obj_set_style_border_color(g_time_btn, C(pal::CARD_EDGE), 0);
  lv_obj_add_event_cb(g_time_btn, time_btn_draw_cb, LV_EVENT_DRAW_MAIN_END, nullptr);
  lv_obj_add_event_cb(g_time_btn, time_btn_clicked_cb, LV_EVENT_CLICKED, nullptr);

  g_time_toast = label(g_time, &rb_font_20, pal::GREEN, "");
  lv_obj_add_flag(g_time_toast, LV_OBJ_FLAG_FLOATING);
  lv_obj_add_flag(g_time_toast, LV_OBJ_FLAG_HIDDEN);

  // empty state over the body
  g_time_empty = box(g_time);
  lv_obj_add_flag(g_time_empty, LV_OBJ_FLAG_FLOATING);
  lv_obj_set_size(g_time_empty, LV_PCT(100), g_h - HEADER_H - FOOTER_H);
  lv_obj_set_pos(g_time_empty, 0, HEADER_H);
  lv_obj_set_style_bg_opa(g_time_empty, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(g_time_empty, C(pal::BG), 0);
  lv_obj_set_style_pad_hor(g_time_empty, 16, 0);
  lv_obj_set_flex_flow(g_time_empty, LV_FLEX_FLOW_COLUMN);
  lv_obj_set_flex_align(g_time_empty, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_row(g_time_empty, 6, 0);
  lv_obj_t* big = box(g_time_empty);
  lv_obj_set_size(big, 64, 64);
  lv_obj_add_event_cb(big, stopwatch_logo_draw_cb, LV_EVENT_DRAW_MAIN, (void*)(intptr_t)100);
  label(g_time_empty, &rb_font_20, pal::PEACH, tr(S_TIME_EMPTY_TITLE));
  lv_obj_t* eb = label(g_time_empty, &rb_font_14, pal::MUTED, tr(S_TIME_EMPTY_BODY));
  lv_obj_set_width(eb, LV_PCT(100));
  lv_label_set_long_mode(eb, LV_LABEL_LONG_WRAP);
  lv_obj_set_style_text_align(eb, LV_TEXT_ALIGN_CENTER, 0);

  // footer
  lv_obj_t* footer = box(g_time);
  lv_obj_set_size(footer, LV_PCT(100), FOOTER_H);
  lv_obj_set_style_pad_hor(footer, 10, 0);
  lv_obj_set_flex_flow(footer, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(footer, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(footer, 6, 0);
  g_time_link_dot = dot(footer, 7, pal::FAINT);
  g_time_status = label(footer, &rb_font_12, pal::MUTED);
  lv_obj_set_flex_grow(g_time_status, 1);
  lv_label_set_long_mode(g_time_status, LV_LABEL_LONG_DOT);
  apps_button(footer);
}

static void time_tick() {
  if (!g_time) return;
  lv_label_set_text(g_time_clock, lv_label_get_text(g_clock));
  const TimeData& t = g_state.time;
  char buf[64], hm[16];
  int64_t today = 0;
  for (int i = 0; i < t.count; i++) today += cust_today(i);
  fmt_hm(today, hm, sizeof hm);
  snprintf(buf, sizeof buf, tr(S_TIME_TODAY_FMT), hm, t.count);
  lv_label_set_text(g_time_sub, t.count ? buf : "");

  const int sel = time_selected();
  if (sel >= 0) {
    fmt_hm(cust_today(sel), hm, sizeof hm);
    snprintf(buf, sizeof buf, tr(S_TODAY_FMT), hm);
    lv_label_set_text(g_time_today, buf);
    fmt_hm(cust_open(sel), hm, sizeof hm);
    snprintf(buf, sizeof buf, tr(S_OPEN_FMT), hm);
    lv_label_set_text(g_time_open, buf);
    lv_obj_set_style_text_color(g_time_open, C(time_running(sel) ? pal::GREEN : pal::TEXT), 0);
    if (t.c[sel].bill_at > 0) {
      char date[16], when[40];
      fmt_date(t.c[sel].bill_at, date, sizeof date);
      fmt_hm(t.c[sel].bill_secs, hm, sizeof hm);
      // the last bill: a tick, its day and what it counted
      snprintf(when, sizeof when, LV_SYMBOL_OK " %s \xC2\xB7 %s", date, hm);
      lv_label_set_text(g_time_bill, when);
    } else {
      lv_label_set_text(g_time_bill, "");
    }
    if (t.run_id[0]) lv_obj_invalidate(g_time_btn);
  }

  // footer: a problem first, else what runs, else the link
  if (g_no_app_until && (int32_t)(g_no_app_until - lv_tick_get()) > 0) {
    lv_label_set_text(g_time_status, tr(S_NO_APP));
    lv_obj_set_style_text_color(g_time_status, C(pal::RED), 0);
  } else if (t.run_id[0] && g_state.clock_valid) {
    char at[12];
    fmt_clock(t.run_start, at, sizeof at);
    snprintf(buf, sizeof buf, tr(S_RUNNING_SINCE), at);
    const int r = time_find(t.run_id);
    if (r >= 0 && r != sel) {
      char line[72];
      snprintf(line, sizeof line, "%s \xC2\xB7 %s", t.c[r].name, buf);
      lv_label_set_text(g_time_status, line);
    } else {
      lv_label_set_text(g_time_status, buf);
    }
    lv_obj_set_style_text_color(g_time_status, C(pal::GREEN), 0);
  } else {
    lv_label_set_text(g_time_status, lv_label_get_text(g_link_label));
    lv_obj_set_style_text_color(g_time_status, C(pal::MUTED), 0);
  }
}

// ------------------------------------------------------------ customer list --
static void close_picker() {
  if (!g_picker) return;
  if (g_picker_timeout) {
    lv_timer_delete(g_picker_timeout);
    g_picker_timeout = nullptr;
  }
  lv_obj_t* old = g_picker;
  g_picker = nullptr;
  lv_screen_load_anim(g_time, LV_SCR_LOAD_ANIM_MOVE_BOTTOM, 180, 0, false);
  lv_obj_delete_delayed(old, 250);
}

// The tile of the shown customer gets the wavy pen line, a running one a green light.
static void picker_tile_draw_cb(lv_event_t* e) {
  const int i = (int)(intptr_t)lv_event_get_user_data(e);
  lv_layer_t* layer = lv_event_get_layer(e);
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  if (time_running(i)) {
    const lv_point_t p = {a.x2 - 10, a.y1 + 10};
    draw_disc(layer, p, 7, pal::GREEN, LV_OPA_30);
    draw_disc(layer, p, 4, pal::GREEN, LV_OPA_COVER);
  }
  if (i == time_selected()) {
    const int32_t cx = (a.x1 + a.x2) / 2, y = a.y2 - 6;
    lv_point_t prev = {cx - 17, y};
    for (int32_t x = cx - 14; x <= cx + 17; x += 3) {
      const lv_point_t q = pt((float)x, y + sinf((x - cx) * 0.45f) * 1.3f);
      draw_line(layer, prev, q, 2, pal::PEACH, LV_OPA_COVER);
      prev = q;
    }
  }
}

static void build_picker() {
  const TimeData& t = g_state.time;
  lv_obj_t* scr = plain_screen();
  lv_obj_set_flex_flow(scr, LV_FLEX_FLOW_COLUMN);

  lv_obj_t* header = box(scr);
  lv_obj_set_size(header, LV_PCT(100), 40);
  lv_obj_set_style_pad_hor(header, 8, 0);
  lv_obj_set_flex_flow(header, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(header, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(header, 8, 0);
  icon_button(header, 40, 32, &rb_font_16, pal::TEXT, LV_SYMBOL_LEFT, [](lv_event_t*) { close_picker(); });
  lv_obj_t* title = label(header, &rb_font_20, pal::TEXT, tr(S_CUSTOMERS));
  lv_obj_set_flex_grow(title, 1);
  char buf[16];
  snprintf(buf, sizeof buf, "%d", t.count);
  label(header, &rb_font_12, pal::MUTED, buf);

  lv_obj_t* grid = box(scr);
  lv_obj_set_width(grid, LV_PCT(100));
  lv_obj_set_flex_grow(grid, 1);
  lv_obj_set_style_pad_hor(grid, 10, 0);
  lv_obj_set_style_pad_bottom(grid, 10, 0);
  lv_obj_set_style_pad_gap(grid, 8, 0);
  lv_obj_set_flex_flow(grid, LV_FLEX_FLOW_ROW_WRAP);
  lv_obj_add_flag(grid, LV_OBJ_FLAG_SCROLLABLE);
  lv_obj_add_flag(grid, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_scroll_dir(grid, LV_DIR_VER);
  lv_obj_set_scrollbar_mode(grid, LV_SCROLLBAR_MODE_ACTIVE);
  const int cols = g_landscape ? 3 : 2;
  const int tw = (g_w - 20 - 8 * (cols - 1)) / cols;
  for (int i = 0; i < t.count; i++) {
    lv_obj_t* tile = lv_obj_create(grid);
    lv_obj_remove_style_all(tile);
    lv_obj_remove_flag(tile, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_add_flag(tile, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_set_size(tile, tw, 100);
    lv_obj_set_style_radius(tile, 10, 0);
    lv_obj_set_style_bg_opa(tile, LV_OPA_COVER, 0);
    lv_obj_set_style_bg_color(tile, C(pal::CARD), 0);
    lv_obj_set_style_bg_color(tile, C(pal::CARD_EDGE), LV_STATE_PRESSED);
    lv_obj_set_style_border_width(tile, 1, 0);
    lv_obj_set_style_border_color(tile, C(pal::CARD_EDGE), 0);
    lv_obj_set_style_pad_hor(tile, 4, 0);
    lv_obj_set_style_pad_row(tile, 3, 0);
    lv_obj_set_flex_flow(tile, LV_FLEX_FLOW_COLUMN);
    lv_obj_set_flex_align(tile, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
    lv_obj_add_event_cb(tile, picker_tile_draw_cb, LV_EVENT_DRAW_MAIN_END, (void*)(intptr_t)i);
    lv_obj_add_event_cb(
        tile,
        [](lv_event_t* e) {
          const int i = (int)(intptr_t)lv_event_get_user_data(e);
          if (i < g_state.time.count) snprintf(g_sel_id, sizeof g_sel_id, "%s", g_state.time.c[i].id);
          close_picker();
          ui_on_time();
        },
        LV_EVENT_CLICKED, (void*)(intptr_t)i);
    cust_icon(tile, 40, t.c[i].icon);
    lv_obj_t* name = label(tile, &rb_font_14, pal::TEXT, t.c[i].name);
    lv_obj_set_size(name, LV_PCT(100), 18);
    lv_label_set_long_mode(name, LV_LABEL_LONG_DOT);
    lv_obj_set_style_text_align(name, LV_TEXT_ALIGN_CENTER, 0);
    char hm[16];
    fmt_hm(cust_open(i), hm, sizeof hm);
    lv_obj_t* open = label(tile, &rb_font_12, time_running(i) ? pal::GREEN : pal::MUTED, hm);
    lv_obj_set_style_margin_bottom(open, 7, 0);
  }

  lv_obj_t* old = g_picker;
  g_picker = scr;
  lv_screen_load_anim(scr, old ? LV_SCR_LOAD_ANIM_NONE : LV_SCR_LOAD_ANIM_MOVE_TOP, old ? 0 : 180, 0, false);
  if (old) lv_obj_delete_delayed(old, 100);
}

static void open_picker() {
  if (g_state.time.count == 0) return;
  build_picker();
  if (g_picker_timeout) lv_timer_delete(g_picker_timeout);
  g_picker_timeout = lv_timer_create([](lv_timer_t*) { close_picker(); }, 45000, nullptr);
  lv_timer_set_repeat_count(g_picker_timeout, 1);
  lv_timer_set_auto_delete(g_picker_timeout, false);
}

void ui_on_time() {
  if (!g_time) return;
  const TimeData& t = g_state.time;
  if (t.count > 0) {
    lv_obj_add_flag(g_time_empty, LV_OBJ_FLAG_HIDDEN);
  } else {
    lv_obj_remove_flag(g_time_empty, LV_OBJ_FLAG_HIDDEN);
    if (g_picker) close_picker();
  }
  // a customer deleted in the app is no longer picked
  if (g_sel_id[0] && time_find(g_sel_id) < 0) g_sel_id[0] = 0;
  const int sel = time_selected();
  lv_obj_set_user_data(g_time_icon, (void*)(intptr_t)(sel >= 0 ? t.c[sel].icon : -1));
  lv_obj_invalidate(g_time_icon);
  lv_label_set_text(g_time_name, sel >= 0 ? t.c[sel].name : "");
  lv_obj_invalidate(g_time_btn);
  if (g_picker && lv_screen_active() == g_picker) build_picker();
  time_tick();
}

static void stopwatch_icon_draw_cb(lv_event_t* e) {
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  const lv_area_t in = {a.x1 + 9, a.y1 + 8, a.x2 - 9, a.y2 - 10};
  draw_stopwatch(lv_event_get_layer(e), in, pal::PEACH, 0x2E2219);
}

// Launcher tile of the Time app: a green light while a timer runs.
static void time_tile_draw_cb(lv_event_t* e) {
  if (!g_state.time.run_id[0]) return;
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  const lv_point_t p = {a.x2 - 11, a.y1 + 11};
  draw_disc(lv_event_get_layer(e), p, 7, pal::GREEN, LV_OPA_30);
  draw_disc(lv_event_get_layer(e), p, 4, pal::GREEN, LV_OPA_COVER);
}

// -------------------------------------------------------------- launcher ---
static lv_obj_t* g_launcher = nullptr;
static lv_obj_t* g_launcher_clock = nullptr;
static lv_timer_t* g_launcher_timeout = nullptr;

static void close_launcher() {
  if (!g_launcher || lv_screen_active() != g_launcher) return;
  if (g_launcher_timeout) lv_timer_pause(g_launcher_timeout);
  lv_screen_load_anim(g_app, LV_SCR_LOAD_ANIM_MOVE_BOTTOM, 200, 0, false);
}

static void open_app(lv_obj_t* scr) {
  g_app = scr;
  close_launcher();
}

// Wavy pen underline under the name of the app that is open. User data: the
// address of the app's screen pointer (the screens are built after the launcher).
static void app_mark_draw_cb(lv_event_t* e) {
  if (*(lv_obj_t**)lv_event_get_user_data(e) != g_app) return;
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  const int32_t cy = (a.y1 + a.y2) / 2;
  lv_point_t prev = {a.x1, cy};
  for (int32_t x = a.x1 + 3; x <= a.x2; x += 3) {
    const lv_point_t q = pt((float)x, cy + sinf((x - a.x1) * 0.45f) * 1.3f);
    draw_line(lv_event_get_layer(e), prev, q, 2, pal::PEACH, LV_OPA_COVER);
    prev = q;
  }
}

static lv_obj_t* app_tile(lv_obj_t* parent, int w, int h);

// One app on the launcher: a tile with its drawn icon on a warm square and its name.
static lv_obj_t* app_entry(lv_obj_t* grid, int w, int h, lv_event_cb_t icon_cb, const char* name, lv_obj_t** scr) {
  lv_obj_t* t = app_tile(grid, w, h);
  lv_obj_add_flag(t, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_style_radius(t, 10, 0);
  lv_obj_set_style_bg_opa(t, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(t, C(pal::CARD), 0);
  lv_obj_set_style_bg_color(t, C(pal::CARD_EDGE), LV_STATE_PRESSED);
  lv_obj_set_style_border_width(t, 1, 0);
  lv_obj_set_style_border_color(t, C(pal::CARD_EDGE), 0);
  lv_obj_set_style_pad_row(t, 6, 0);
  lv_obj_add_event_cb(t, [](lv_event_t* e) { open_app(*(lv_obj_t**)lv_event_get_user_data(e)); }, LV_EVENT_CLICKED,
                      scr);
  lv_obj_t* icon = box(t);
  lv_obj_set_size(icon, 58, 58);
  lv_obj_set_style_radius(icon, 14, 0);
  lv_obj_set_style_bg_opa(icon, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(icon, C(0x4A3426), 0);
  lv_obj_set_style_bg_grad_color(icon, C(0x2A1F18), 0);
  lv_obj_set_style_bg_grad_dir(icon, LV_GRAD_DIR_VER, 0);
  lv_obj_set_style_border_width(icon, 1, 0);
  lv_obj_set_style_border_color(icon, C(0x5A4232), 0);
  lv_obj_add_event_cb(icon, icon_cb, LV_EVENT_DRAW_MAIN_END, nullptr);
  label(t, &rb_font_14, pal::TEXT, name);
  lv_obj_t* mark = box(t);
  lv_obj_set_size(mark, 34, 5);
  lv_obj_add_event_cb(mark, app_mark_draw_cb, LV_EVENT_DRAW_MAIN, scr);
  return t;
}

static void pump_icon_draw_cb(lv_event_t* e) {
  lv_area_t a;
  lv_obj_get_coords((lv_obj_t*)lv_event_get_target(e), &a);
  const lv_area_t in = {a.x1 + 10, a.y1 + 9, a.x2 - 9, a.y2 - 10};
  draw_pump(lv_event_get_layer(e), in, pal::PEACH, 0x2E2219);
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
  lv_obj_set_style_pad_bottom(grid, 40, 0);  // leave the close button free
  lv_obj_set_flex_align(grid, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);

  const int cols = g_landscape ? 3 : 2;
  const int tw = (g_w - 24 - 10 * (cols - 1)) / cols;
  const int th = g_landscape ? 112 : 102;

  app_entry(grid, tw, th, tracker_icon_draw_cb, tr(S_APP_TRACKER), &g_home);
  app_entry(grid, tw, th, pump_icon_draw_cb, tr(S_APP_FUEL), &g_fuel);
  lv_obj_t* time_tile = app_entry(grid, tw, th, stopwatch_icon_draw_cb, tr(S_APP_TIME), &g_time);
  lv_obj_add_event_cb(time_tile, time_tile_draw_cb, LV_EVENT_DRAW_MAIN_END, nullptr);

  // room for the next apps: fill the last row
  for (int i = 3; i % cols; i++) {
    lv_obj_t* slot = app_tile(grid, tw, th);
    lv_obj_add_event_cb(slot, slot_draw_cb, LV_EVENT_DRAW_MAIN, nullptr);
  }

  lv_obj_t* back = icon_button(g_launcher, 56, 28, &rb_font_14, pal::MUTED, LV_SYMBOL_DOWN,
                               [](lv_event_t*) { close_launcher(); });
  lv_obj_add_flag(back, LV_OBJ_FLAG_FLOATING);
  lv_obj_align(back, LV_ALIGN_BOTTOM_MID, 0, -6);

  // Unattended, the launcher goes back to the app it was opened from.
  g_launcher_timeout = lv_timer_create([](lv_timer_t*) { close_launcher(); }, 45000, nullptr);
  lv_timer_pause(g_launcher_timeout);
}

static void open_launcher() {
  if (lv_screen_active() != g_app) return;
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
  if (start_screen == g_app && lv_screen_active() == g_app && start_y >= g_h - SWIPE_ZONE &&
      start_y - y >= SWIPE_DIST) {
    fired = true;
    open_launcher();
  } else if (start_screen == g_launcher && lv_screen_active() == g_launcher && y - start_y >= SWIPE_DIST) {
    fired = true;
    close_launcher();
  }
  // A swipe that began on a footer button must not end as a tap on it.
  if (fired) lv_indev_reset(nullptr, nullptr);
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
  icons_init();
  build_home();
  build_fuel();
  build_time();
  g_app = g_home;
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
  ui_on_fuel();
  ui_on_time();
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
  fuel_tick();
  time_tick();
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
  if (g_fuel_link_dot) lv_obj_set_style_bg_color(g_fuel_link_dot, C(color), 0);
  if (g_time_link_dot) lv_obj_set_style_bg_color(g_time_link_dot, C(color), 0);
  lv_label_set_text(g_link_label, tr(text));
  refresh_mood();
  if (link == LinkState::Connected) play_found();
}
