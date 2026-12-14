#!/bin/bash
# Regenerates firmware/display/fonts/rb_font_*.bin (LVGL binary fonts the Rust UI loads):
# Montserrat Medium with ASCII + Latin-1 (German umlauts etc.) plus the FontAwesome
# symbols LVGL's built-in fonts carry (LV_SYMBOL_*). Needs node (npx) and the LVGL
# submodule (git submodule update --init firmware/lvgl).
set -e
cd "$(dirname "$0")/.."
D=lvgl/scripts/built_in_font
SYMS="61441,61448,61451,61452,61453,61457,61459,61461,61465,61468,61473,61478,61479,61480,61502,61507,61512,61515,61516,61517,61521,61522,61523,61524,61543,61544,61550,61552,61553,61556,61559,61560,61561,61563,61587,61589,61636,61637,61639,61641,61664,61671,61674,61683,61724,61732,61787,61931,62016,62017,62018,62019,62020,62087,62099,62212,62189,62810,63426,63650"
for s in 12 14 16 20 28; do
  npx -y lv_font_conv@1.5.2 --no-compress --no-prefilter --bpp 4 --size $s \
    --font $D/Montserrat-Medium.ttf -r 0x20-0x7F,0xA0-0xFF,0x2022,0x2026,0x2013,0x2014,0x20AC \
    --font $D/FontAwesome5-Solid+Brands+Regular.woff -r $SYMS \
    --format bin -o display/fonts/rb_font_$s.bin --force-fast-kern-format
done
