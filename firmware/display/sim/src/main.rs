use rb_ui::lv::*;

fn main() {
    unsafe {
        lv_init();
        let disp = lv_display_create(320, 240);
        let _ = disp;
        let f = include_bytes!("../../fonts/rb_font_20.bin");
        let font = lv_binfont_create_from_buffer(f.as_ptr() as *mut _, f.len() as u32);
        println!("font line height {}", lv_font_get_line_height(font));
    }
}
