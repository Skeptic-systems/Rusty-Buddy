// Rusty Buddy screen: a warm, low-glare dashboard for AI usage limits.
//
// Search: shown until the app answers; the buddy looks left and right for it.
// Setup:  first boot without the app: where to get it (QR code + link), "OK" goes to Search.
// Home:   header (buddy + mood + clock), one card per provider, footer (link, costs, refresh)
// Detail: tap a card to see every limit window of that provider with its reset time.
// Costs:  the "$" button: estimated API value per day for the last two weeks.

#include "ui.h"

#include <Arduino.h>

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
    "Hi, I'm Rusty Buddy!",
    "Install the Rusty Buddy app on your computer. Scan the code or visit:",
    "OK, done!",
    "Found you!",
    "Getting your usage...",
    "Costs",
    "API value",
    "Today",
    "7 days",
    "30 days",
    "API value, 30 days",
};

static const char* const STR_DE[S_COUNT] = {
    "Rusty Buddy",
    "Alles gemuetlich",
    "Laeuft gut",
    "Langsam machen",
    "Kurze Pause",
    "Zzz...",
    "Warte auf PC",
    "Warte auf App",
    "Verbunden",
    "PC offline",
    "PC schlaeft",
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
    "Auf diesem PC wurde kein Login fuer\nClaude Code oder Codex gefunden.",
    "Suche die App",
    "Stell sicher, dass Rusty Buddy auf deinem Computer laeuft.",
    "App holen",
    "Hi, ich bin Rusty Buddy!",
    "Installiere die Rusty-Buddy-App auf deinem Computer. Scanne den Code oder besuche:",
    "OK, erledigt!",
    "Gefunden!",
    "Hole deine Nutzung...",
    "Kosten",
    "API-Wert",
    "Heute",
    "7 Tage",
    "30 Tage",
    "API-Wert, 30 Tage",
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

static lv_obj_t* make_arc(lv_obj_t* parent, int size, int width) {
  lv_obj_t* a = lv_arc_create(parent);
  lv_obj_set_size(a, size, size);
  lv_obj_remove_style(a, nullptr, LV_PART_KNOB);
  lv_obj_remove_flag(a, LV_OBJ_FLAG_CLICKABLE);
  lv_arc_set_rotation(a, 135);
  lv_arc_set_bg_angles(a, 0, 270);
  lv_arc_set_range(a, 0, 100);
  lv_arc_set_value(a, 0);
  lv_obj_set_style_pad_all(a, 0, 0);
  lv_obj_set_style_arc_width(a, width, LV_PART_MAIN);
  lv_obj_set_style_arc_width(a, width, LV_PART_INDICATOR);
  lv_obj_set_style_arc_color(a, C(pal::TRACK), LV_PART_MAIN);
  lv_obj_set_style_arc_rounded(a, true, LV_PART_MAIN);
  lv_obj_set_style_arc_rounded(a, true, LV_PART_INDICATOR);
  return a;
}

// Accent colour, warming up as a limit fills.
static uint32_t level_color(int used, uint32_t accent) {
  if (used >= 90) return pal::RED;
  if (used >= 75) return pal::AMBER;
  return accent;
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
enum class Mood { Happy, Neutral, Worried, Sleepy };

struct Buddy {
  lv_obj_t* face;
  lv_obj_t* eye_l;
  lv_obj_t* eye_r;
  lv_obj_t* blush_l;
  lv_obj_t* blush_r;
  lv_obj_t* smile;  // arc
  lv_obj_t* flat;   // straight mouth
  Mood mood;
  int size;
  int look;     // horizontal gaze offset in px
  bool closed;  // mid-blink
};

static Buddy g_buddy;
static Buddy g_search_buddy;

static void buddy_eyes(Buddy& b, bool closed) {
  b.closed = closed;
  int ew = b.size / 8;
  int eh = closed || b.mood == Mood::Sleepy ? 2 : b.size / 4;
  lv_obj_set_size(b.eye_l, ew, eh);
  lv_obj_set_size(b.eye_r, ew, eh);
  lv_obj_align(b.eye_l, LV_ALIGN_CENTER, -b.size / 5 + b.look, -b.size / 10);
  lv_obj_align(b.eye_r, LV_ALIGN_CENTER, b.size / 5 + b.look, -b.size / 10);
}

// Animation callbacks: `v` is -100..100 for the gaze, pixels for the hop.
static void look_anim_cb(void* var, int32_t v) {
  Buddy* b = (Buddy*)var;
  b->look = v * b->size / 1000;
  buddy_eyes(*b, b->closed);
}

static void hop_anim_cb(void* var, int32_t v) { lv_obj_set_style_translate_y((lv_obj_t*)var, v, 0); }

static void buddy_set_mood(Buddy& b, Mood m) {
  b.mood = m;
  buddy_eyes(b, false);
  bool arc_mouth = m == Mood::Happy || m == Mood::Worried;
  if (arc_mouth) {
    lv_obj_remove_flag(b.smile, LV_OBJ_FLAG_HIDDEN);
    lv_obj_add_flag(b.flat, LV_OBJ_FLAG_HIDDEN);
    if (m == Mood::Happy) {
      lv_arc_set_bg_angles(b.smile, 20, 160);  // bottom half: smile
      lv_obj_align(b.smile, LV_ALIGN_CENTER, 0, b.size / 16);
    } else {
      lv_arc_set_bg_angles(b.smile, 200, 340);  // top half: frown
      lv_obj_align(b.smile, LV_ALIGN_CENTER, 0, b.size / 4);
    }
  } else {
    lv_obj_add_flag(b.smile, LV_OBJ_FLAG_HIDDEN);
    lv_obj_remove_flag(b.flat, LV_OBJ_FLAG_HIDDEN);
  }
  lv_obj_set_style_bg_color(b.face, C(m == Mood::Worried ? 0xF0A27E : pal::PEACH), 0);
  lv_opa_t blush = m == Mood::Sleepy ? LV_OPA_TRANSP : LV_OPA_60;
  lv_obj_set_style_bg_opa(b.blush_l, blush, 0);
  lv_obj_set_style_bg_opa(b.blush_r, blush, 0);
}

static void buddy_create(Buddy& b, lv_obj_t* parent, int size) {
  b.size = size;
  b.look = 0;
  b.closed = false;
  b.face = box(parent);
  lv_obj_set_size(b.face, size, size);
  lv_obj_set_style_radius(b.face, size * 3 / 10, 0);
  lv_obj_set_style_bg_opa(b.face, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(b.face, C(pal::PEACH), 0);

  b.eye_l = box(b.face);
  b.eye_r = box(b.face);
  for (lv_obj_t* e : {b.eye_l, b.eye_r}) {
    lv_obj_set_style_bg_opa(e, LV_OPA_COVER, 0);
    lv_obj_set_style_bg_color(e, C(pal::COCOA), 0);
    lv_obj_set_style_radius(e, LV_RADIUS_CIRCLE, 0);
  }

  b.blush_l = dot(b.face, size / 6, 0xE98A7A);
  b.blush_r = dot(b.face, size / 6, 0xE98A7A);
  lv_obj_align(b.blush_l, LV_ALIGN_CENTER, -size * 3 / 10, size / 8);
  lv_obj_align(b.blush_r, LV_ALIGN_CENTER, size * 3 / 10, size / 8);

  b.smile = lv_arc_create(b.face);
  lv_obj_remove_style(b.smile, nullptr, LV_PART_KNOB);
  lv_obj_remove_style(b.smile, nullptr, LV_PART_INDICATOR);
  lv_obj_remove_flag(b.smile, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_size(b.smile, size * 2 / 5, size * 2 / 5);
  lv_obj_set_style_arc_width(b.smile, size > 40 ? 3 : 2, LV_PART_MAIN);
  lv_obj_set_style_arc_color(b.smile, C(pal::COCOA), LV_PART_MAIN);
  lv_obj_set_style_arc_rounded(b.smile, true, LV_PART_MAIN);
  lv_obj_set_style_pad_all(b.smile, 0, 0);

  b.flat = box(b.face);
  lv_obj_set_size(b.flat, size / 4, 2);
  lv_obj_set_style_bg_opa(b.flat, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(b.flat, C(pal::COCOA), 0);
  lv_obj_set_style_radius(b.flat, 1, 0);
  lv_obj_align(b.flat, LV_ALIGN_CENTER, 0, size / 5);

  buddy_set_mood(b, Mood::Sleepy);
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
    int h = (g_h - 44 - 26 - 8 * (visible + 1)) / visible;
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
  c.name_dot = dot(top, 8, pal::MUTED);
  c.name = label(top, &lv_font_montserrat_16, pal::TEXT);
  // Fixed base width + grow: takes the remaining space and never wraps.
  lv_obj_set_size(c.name, 10, 20);
  lv_obj_set_flex_grow(c.name, 1);
  lv_label_set_long_mode(c.name, LV_LABEL_LONG_DOT);
  c.plan = label(top, &lv_font_montserrat_12, pal::MUTED);

  // gauge
  lv_obj_t* gauge = box(c.card);
  lv_obj_set_size(gauge, arc_size, arc_size);
  c.arc = make_arc(gauge, arc_size, 7);
  lv_obj_center(c.arc);
  c.pct = label(gauge, &lv_font_montserrat_20, pal::TEXT, "--");
  lv_obj_align(c.pct, LV_ALIGN_CENTER, 0, -4);
  c.arc_caption = label(gauge, &lv_font_montserrat_12, pal::MUTED);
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
  c.sec_label = label(sec, &lv_font_montserrat_12, pal::MUTED);
  c.sec_pct = label(sec, &lv_font_montserrat_12, pal::TEXT);
  c.sec_bar = make_bar(text_col, 6);

  c.reset = label(text_col, &lv_font_montserrat_12, pal::MUTED);
  c.error = label(text_col, &lv_font_montserrat_12, pal::RED);
  lv_obj_set_width(c.error, LV_PCT(100));
  lv_label_set_long_mode(c.error, LV_LABEL_LONG_DOT);
  lv_obj_add_flag(c.error, LV_OBJ_FLAG_HIDDEN);
}

static void update_card(Card& c, const Provider& p) {
  uint32_t accent = p.color ? p.color : pal::MUTED;
  lv_obj_set_style_bg_color(c.name_dot, C(p.ok ? accent : pal::RED), 0);
  lv_label_set_text(c.name, p.name);
  lv_label_set_text(c.plan, p.plan);

  const UsageWindow* prim = p.window_count > 0 ? &p.windows[0] : nullptr;
  const UsageWindow* sec = p.window_count > 1 ? &p.windows[1] : nullptr;

  if (prim && prim->used >= 0) {
    lv_arc_set_value(c.arc, prim->used);
    lv_obj_set_style_arc_color(c.arc, C(level_color(prim->used, accent)), LV_PART_INDICATOR);
    lv_label_set_text_fmt(c.pct, "%d%%", prim->used);
    lv_label_set_text(c.arc_caption, prim->label);
  } else {
    lv_arc_set_value(c.arc, 0);
    lv_label_set_text(c.pct, "--");
    lv_label_set_text(c.arc_caption, prim ? prim->label : "");
  }

  if (sec && sec->used >= 0) {
    lv_label_set_text(c.sec_label, sec->label);
    lv_label_set_text_fmt(c.sec_pct, "%d%%", sec->used);
    lv_bar_set_value(c.sec_bar, sec->used, LV_ANIM_ON);
    lv_obj_set_style_bg_color(c.sec_bar, C(level_color(sec->used, accent)), LV_PART_INDICATOR);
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
  lv_obj_t* titles = box(header);
  lv_obj_set_flex_grow(titles, 1);
  lv_obj_set_height(titles, LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(titles, LV_FLEX_FLOW_COLUMN);
  label(titles, &lv_font_montserrat_14, pal::TEXT, tr(S_TITLE));
  g_mood_label = label(titles, &lv_font_montserrat_12, pal::MUTED);
  g_clock = label(header, &lv_font_montserrat_20, pal::TEXT, "--:--");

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
  lv_obj_set_size(g_waiting, LV_PCT(100), g_h - 44 - 26);
  lv_obj_set_pos(g_waiting, 0, 44);
  lv_obj_set_flex_flow(g_waiting, LV_FLEX_FLOW_COLUMN);
  lv_obj_set_flex_align(g_waiting, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_row(g_waiting, 6, 0);
  g_wait_title = label(g_waiting, &lv_font_montserrat_28, pal::PEACH, tr(S_WAIT_TITLE));
  g_wait_body = label(g_waiting, &lv_font_montserrat_14, pal::MUTED, tr(S_WAIT_BODY));
  lv_obj_set_style_text_align(g_wait_body, LV_TEXT_ALIGN_CENTER, 0);

  // footer
  lv_obj_t* footer = box(g_home);
  lv_obj_set_size(footer, LV_PCT(100), 26);
  lv_obj_set_style_pad_hor(footer, 10, 0);
  lv_obj_set_flex_flow(footer, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(footer, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  lv_obj_set_style_pad_column(footer, 6, 0);
  g_link_dot = dot(footer, 7, pal::FAINT);
  g_link_label = label(footer, &lv_font_montserrat_12, pal::MUTED, tr(S_LINK_WAIT));
  g_updated = label(footer, &lv_font_montserrat_12, pal::FAINT);
  lv_obj_set_flex_grow(g_updated, 1);
  lv_obj_set_style_text_align(g_updated, LV_TEXT_ALIGN_RIGHT, 0);
  lv_label_set_long_mode(g_updated, LV_LABEL_LONG_DOT);

  g_cost_btn = lv_obj_create(footer);
  lv_obj_remove_style_all(g_cost_btn);
  lv_obj_set_size(g_cost_btn, 30, 22);
  lv_obj_set_style_radius(g_cost_btn, 11, 0);
  lv_obj_set_style_bg_opa(g_cost_btn, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(g_cost_btn, C(pal::CARD), 0);
  lv_obj_set_style_bg_color(g_cost_btn, C(pal::CARD_EDGE), LV_STATE_PRESSED);
  lv_obj_set_ext_click_area(g_cost_btn, 8);
  lv_obj_add_event_cb(g_cost_btn, [](lv_event_t*) { open_costs(); }, LV_EVENT_CLICKED, nullptr);
  lv_obj_center(label(g_cost_btn, &lv_font_montserrat_14, pal::PEACH, "$"));
  lv_obj_add_flag(g_cost_btn, LV_OBJ_FLAG_HIDDEN);

  lv_obj_t* refresh = lv_obj_create(footer);
  lv_obj_remove_style_all(refresh);
  lv_obj_set_size(refresh, 30, 22);
  lv_obj_set_style_radius(refresh, 11, 0);
  lv_obj_set_style_bg_opa(refresh, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(refresh, C(pal::CARD), 0);
  lv_obj_set_style_bg_color(refresh, C(pal::CARD_EDGE), LV_STATE_PRESSED);
  lv_obj_set_ext_click_area(refresh, 8);
  lv_obj_add_event_cb(refresh, refresh_clicked_cb, LV_EVENT_CLICKED, nullptr);
  lv_obj_t* icon = label(refresh, &lv_font_montserrat_12, pal::MUTED, LV_SYMBOL_REFRESH);
  lv_obj_center(icon);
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

  lv_obj_t* back = lv_obj_create(header);
  lv_obj_remove_style_all(back);
  lv_obj_set_size(back, 34, 28);
  lv_obj_set_style_radius(back, 14, 0);
  lv_obj_set_style_bg_opa(back, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(back, C(pal::CARD), 0);
  lv_obj_set_style_bg_color(back, C(pal::CARD_EDGE), LV_STATE_PRESSED);
  lv_obj_set_ext_click_area(back, 8);
  lv_obj_add_event_cb(back, back_clicked_cb, LV_EVENT_CLICKED, nullptr);
  lv_obj_center(label(back, &lv_font_montserrat_14, pal::TEXT, LV_SYMBOL_LEFT));

  dot(header, 10, p.ok ? accent : pal::RED);
  lv_obj_t* name = label(header, &lv_font_montserrat_20, pal::TEXT, p.name);
  lv_obj_set_flex_grow(name, 1);
  label(header, &lv_font_montserrat_12, pal::MUTED, p.plan);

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
    label(row, &lv_font_montserrat_14, pal::TEXT, w.label);
    if (w.used >= 0) {
      snprintf(buf, sizeof buf, "%d%%", w.used);
    } else {
      snprintf(buf, sizeof buf, "--");
    }
    label(row, &lv_font_montserrat_14, w.used >= 0 ? level_color(w.used, pal::TEXT) : pal::MUTED, buf);
    lv_obj_t* bar = make_bar(row, 8);
    lv_bar_set_value(bar, w.used > 0 ? w.used : 0, LV_ANIM_OFF);
    lv_obj_set_style_bg_color(bar, C(level_color(w.used, accent)), LV_PART_INDICATOR);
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
      label(row, &lv_font_montserrat_12, pal::MUTED, line);
    }
  }
  if (p.window_count == 0) label(list, &lv_font_montserrat_14, pal::MUTED, tr(S_NO_LIMITS));
  if (!p.ok && p.error[0]) {
    lv_obj_t* err = label(list, &lv_font_montserrat_12, pal::RED, p.error);
    lv_obj_set_width(err, LV_PCT(100));
    lv_label_set_long_mode(err, LV_LABEL_LONG_WRAP);
  }
  if (p.account[0]) {
    snprintf(buf, sizeof buf, "%s: %s", tr(S_ACCOUNT), p.account);
    lv_obj_t* acc = label(list, &lv_font_montserrat_12, pal::FAINT, buf);
    lv_obj_set_width(acc, LV_PCT(100));
    lv_label_set_long_mode(acc, LV_LABEL_LONG_DOT);
  }
  if (p.cost30 >= 0) {
    char money[16];
    fmt_money(p.cost30, money, sizeof money);
    snprintf(buf, sizeof buf, "%s: %s", tr(S_COST_30), money);
    label(list, &lv_font_montserrat_12, pal::MUTED, buf);
  }
  fmt_ago(p.updated, buf, sizeof buf);
  if (buf[0]) label(list, &lv_font_montserrat_12, pal::FAINT, buf);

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

static lv_obj_t* round_button(lv_obj_t* parent, const char* text, bool primary, lv_event_cb_t cb) {
  lv_obj_t* b = lv_obj_create(parent);
  lv_obj_remove_style_all(b);
  lv_obj_set_size(b, LV_SIZE_CONTENT, 34);
  lv_obj_set_style_pad_hor(b, 18, 0);
  lv_obj_set_style_radius(b, 17, 0);
  lv_obj_set_style_bg_opa(b, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(b, C(primary ? 0x8A5A40 : pal::CARD), 0);
  lv_obj_set_style_bg_color(b, C(primary ? 0xA06A4C : pal::CARD_EDGE), LV_STATE_PRESSED);
  lv_obj_set_style_border_width(b, primary ? 0 : 1, 0);
  lv_obj_set_style_border_color(b, C(pal::CARD_EDGE), 0);
  lv_obj_set_ext_click_area(b, 6);
  lv_obj_add_event_cb(b, cb, LV_EVENT_CLICKED, nullptr);
  lv_obj_t* l = label(b, &lv_font_montserrat_14, primary ? pal::TEXT : pal::MUTED, text);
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
  lv_obj_t* back = lv_obj_create(header);
  lv_obj_remove_style_all(back);
  lv_obj_set_size(back, 34, 28);
  lv_obj_set_style_radius(back, 14, 0);
  lv_obj_set_style_bg_opa(back, LV_OPA_COVER, 0);
  lv_obj_set_style_bg_color(back, C(pal::CARD), 0);
  lv_obj_set_style_bg_color(back, C(pal::CARD_EDGE), LV_STATE_PRESSED);
  lv_obj_set_ext_click_area(back, 8);
  lv_obj_add_event_cb(back, [](lv_event_t*) { close_costs(); }, LV_EVENT_CLICKED, nullptr);
  lv_obj_center(label(back, &lv_font_montserrat_14, pal::TEXT, LV_SYMBOL_LEFT));
  lv_obj_t* title = label(header, &lv_font_montserrat_20, pal::TEXT, tr(S_COSTS));
  lv_obj_set_flex_grow(title, 1);
  label(header, &lv_font_montserrat_12, pal::MUTED, tr(S_API_VALUE));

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
    label(tile, &lv_font_montserrat_12, pal::MUTED, tr(t.caption));
    fmt_money(t.cents, money, sizeof money);
    label(tile, g_landscape ? &lv_font_montserrat_16 : &lv_font_montserrat_14, pal::TEXT, money);
  }

  // daily bars, one colour per tool
  lv_obj_t* area = box(scr);
  lv_obj_set_width(area, LV_PCT(100));
  lv_obj_set_flex_grow(area, 1);
  lv_obj_set_style_pad_hor(area, 10, 0);
  lv_obj_set_style_pad_top(area, 8, 0);
  lv_obj_set_flex_flow(area, LV_FLEX_FLOW_COLUMN);

  int32_t max_v = 0;
  for (int s = 0; s < c.series_count; s++)
    for (int d = 0; d < COST_DAYS; d++) max_v = max(max_v, c.series[s].days[d]);
  static const int32_t steps[] = {50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000, 50000, 100000, 200000, 500000};
  int32_t step = 1000000;
  for (int32_t s : steps) {
    if (max_v <= s * 3) {
      step = s;
      break;
    }
  }

  lv_obj_t* ch = lv_chart_create(area);
  lv_obj_remove_flag(ch, LV_OBJ_FLAG_CLICKABLE);
  lv_obj_set_width(ch, LV_PCT(100));
  lv_obj_set_flex_grow(ch, 1);
  lv_obj_set_style_bg_opa(ch, LV_OPA_TRANSP, 0);
  lv_obj_set_style_border_width(ch, 0, 0);
  lv_obj_set_style_radius(ch, 0, 0);
  lv_obj_set_style_pad_all(ch, 0, 0);
  lv_obj_set_style_line_color(ch, C(pal::CARD_EDGE), LV_PART_MAIN);
  lv_obj_set_style_line_width(ch, 1, LV_PART_MAIN);
  lv_obj_set_style_pad_column(ch, g_landscape ? 6 : 4, LV_PART_MAIN);  // gap between days
  lv_obj_set_style_pad_column(ch, 1, LV_PART_ITEMS);                    // gap between tools
  lv_obj_set_style_radius(ch, 2, LV_PART_ITEMS);
  lv_chart_set_type(ch, LV_CHART_TYPE_BAR);
  lv_chart_set_point_count(ch, COST_DAYS);
  lv_chart_set_div_line_count(ch, 4, 0);
  lv_chart_set_range(ch, LV_CHART_AXIS_PRIMARY_Y, 0, step * 3);
  for (int s = 0; s < c.series_count; s++) {
    lv_chart_series_t* ser = lv_chart_add_series(ch, C(c.series[s].color), LV_CHART_AXIS_PRIMARY_Y);
    for (int d = 0; d < COST_DAYS; d++) lv_chart_set_value_by_id(ch, ser, d, c.series[s].days[d]);
  }
  lv_chart_refresh(ch);
  fmt_money(step * 3, money, sizeof money);
  lv_obj_t* top = label(ch, &lv_font_montserrat_12, pal::FAINT, money);
  lv_obj_add_flag(top, LV_OBJ_FLAG_FLOATING);
  lv_obj_align(top, LV_ALIGN_TOP_LEFT, 0, 2);

  lv_obj_t* xrow = box(area);
  lv_obj_set_size(xrow, LV_PCT(100), LV_SIZE_CONTENT);
  lv_obj_set_flex_flow(xrow, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(xrow, LV_FLEX_ALIGN_SPACE_BETWEEN, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  for (int i = 0; i < 3; i++) label(xrow, &lv_font_montserrat_12, pal::MUTED, c.x_labels[i]);

  // legend: identity never by colour alone
  lv_obj_t* legend = box(scr);
  lv_obj_set_size(legend, LV_PCT(100), 26);
  lv_obj_set_style_pad_hor(legend, 10, 0);
  lv_obj_set_style_pad_column(legend, 6, 0);
  lv_obj_set_flex_flow(legend, LV_FLEX_FLOW_ROW);
  lv_obj_set_flex_align(legend, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
  char line[48];
  for (int s = 0; s < c.series_count; s++) {
    dot(legend, 8, c.series[s].color);
    fmt_money(c.series[s].month, money, sizeof money);
    snprintf(line, sizeof line, "%s %s%s", c.series[s].name, money, s + 1 < c.series_count ? "   " : "");
    label(legend, &lv_font_montserrat_12, pal::TEXT, line);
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

  g_search_title = label(g_search, &lv_font_montserrat_20, pal::PEACH, tr(S_SEARCH_TITLE));
  g_search_body = label(g_search, &lv_font_montserrat_14, pal::MUTED, tr(S_SEARCH_BODY));
  lv_obj_set_width(g_search_body, g_landscape ? 260 : g_w - 28);
  lv_label_set_long_mode(g_search_body, LV_LABEL_LONG_WRAP);
  lv_obj_set_style_text_align(g_search_body, LV_TEXT_ALIGN_CENTER, 0);
  g_search_help = round_button(g_search, tr(S_GET_APP), false, [](lv_event_t*) { show_setup(); });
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
  lv_obj_t* title = label(col, &lv_font_montserrat_16, pal::PEACH, tr(S_SETUP_TITLE));
  lv_obj_t* body = label(col, &lv_font_montserrat_12, pal::TEXT, tr(S_SETUP_BODY));
  lv_obj_t* url = label(col, &lv_font_montserrat_12, pal::PEACH, g_landscape ? RB_APP_URL_SHORT : RB_APP_URL_WIDE);
  for (lv_obj_t* l : {title, body, url}) {
    lv_obj_set_width(l, LV_PCT(100));
    lv_label_set_long_mode(l, LV_LABEL_LONG_WRAP);
    lv_obj_set_style_text_align(l, g_landscape ? LV_TEXT_ALIGN_LEFT : LV_TEXT_ALIGN_CENTER, 0);
  }
  lv_obj_t* ok = round_button(col, tr(S_SETUP_OK), true, [](lv_event_t*) {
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
  buddy_set_mood(g_search_buddy, Mood::Happy);
  lv_label_set_text(g_search_title, tr(S_FOUND_TITLE));
  lv_label_set_text(g_search_body, tr(S_FOUND_BODY));
  lv_obj_add_flag(g_search_help, LV_OBJ_FLAG_HIDDEN);

  lv_anim_t a;
  lv_anim_init(&a);
  lv_anim_set_var(&a, g_search_buddy.face);
  lv_anim_set_exec_cb(&a, hop_anim_cb);
  lv_anim_set_values(&a, 0, -12);
  lv_anim_set_duration(&a, 200);
  lv_anim_set_playback_duration(&a, 220);
  lv_anim_set_repeat_count(&a, 3);
  lv_anim_set_path_cb(&a, lv_anim_path_ease_out);
  lv_anim_start(&a);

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
  fmt_ago(newest, buf, sizeof buf);
  lv_label_set_text(g_updated, buf);
}

void ui_set_link(LinkState link) {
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
