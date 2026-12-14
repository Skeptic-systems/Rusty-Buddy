//! Draws test lines on a canvas and counts the pixels they cover. Checks the MSVC fix
//! in lvgl-sys/build.rs: without it, slanted lines come out as a few dots.
use rb_ui::lv::*;

unsafe extern "C" fn tick_cb() -> u32 {
    0
}

fn ink(cv: Obj) -> usize {
    let mut n = 0;
    for y in 0..100 {
        for x in 0..100 {
            let p = unsafe { lv_canvas_get_px(cv, x, y) };
            if p.red > 100 {
                n += 1;
            }
        }
    }
    n
}

fn main() {
    unsafe {
        lv_init();
        lv_tick_set_cb(Some(tick_cb));
        let _d = lv_display_create(320, 240);
        let buf = lv_draw_buf_create(100, 100, LV_COLOR_FORMAT_RGB565 as _, 0);
        let cv = lv_canvas_create(lv_screen_active());
        lv_canvas_set_draw_buf(cv, buf);
        for (w, round, p2) in [
            (1, false, (90, 90)),
            (3, false, (90, 90)),
            (3, true, (90, 90)),
            (3, false, (90, 10)),
            (3, false, (90, 50)),
            (3, false, (10, 90)),
        ] {
            lv_canvas_fill_bg(cv, c(0), 255);
            let mut raw = Raw::<512>::new();
            let layer = raw.ptr::<lv_layer_t>();
            lv_canvas_init_layer(cv, layer);
            let mut l = lv_draw_line_dsc_t::default();
            lv_draw_line_dsc_init(&mut l);
            l.p1.x = 10 as _;
            l.p1.y = 10 as _;
            l.p2.x = p2.0 as _;
            l.p2.y = p2.1 as _;
            l.width = w;
            l.color = c(0xFFFFFF);
            l.opa = 255;
            rb_line_round(&mut l, round);
            lv_draw_line(layer, &l);
            lv_canvas_finish_layer(cv, layer);
            println!("w {w} round {round} to {p2:?}: {} px", ink(cv));
        }
    }
}
