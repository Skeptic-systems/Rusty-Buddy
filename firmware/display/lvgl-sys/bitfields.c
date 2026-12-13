/* Setters for the few LVGL bitfields Rust writes. Only built for MSVC hosts (the PC
 * simulator): MSVC lays out bitfields of mixed types differently from what bindgen
 * assumes, so the generated accessors would write the wrong bits there. */
#include "lvgl.h"
#include "src/lvgl_private.h"

void rb_line_round(lv_draw_line_dsc_t* d, bool on) {
  d->round_start = on;
  d->round_end = on;
}

void rb_arc_rounded(lv_draw_arc_dsc_t* d, bool on) { d->rounded = on; }

void rb_label_text_local(lv_draw_label_dsc_t* d, bool on) { d->text_local = on; }

/* lv_layer_t comes out opaque on MSVC (it holds such bitfields further down). */
lv_area_t rb_layer_clip(lv_layer_t* layer) { return layer->_clip_area; }
void rb_layer_set_clip(lv_layer_t* layer, const lv_area_t* a) { layer->_clip_area = *a; }
