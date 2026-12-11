#!/bin/bash
# Regenerates src/fonts/rb_font_*.c: Montserrat Medium with ASCII + Latin-1 (German
# umlauts etc.) plus the FontAwesome symbols LVGL's built-in fonts carry (LV_SYMBOL_*).
# Needs node (npx) and the LVGL sources from `pio run`.
set -e
cd "$(dirname "$0")/.."
D=.pio/libdeps/freenove_s3_28/lvgl/scripts/built_in_font
SYMS="61441,61448,61451,61452,61453,61457,61459,61461,61465,61468,61473,61478,61479,61480,61502,61507,61512,61515,61516,61517,61521,61522,61523,61524,61543,61544,61550,61552,61553,61556,61559,61560,61561,61563,61587,61589,61636,61637,61639,61641,61664,61671,61674,61683,61724,61732,61787,61931,62016,62017,62018,62019,62020,62087,62099,62212,62189,62810,63426,63650"
for s in 12 14 16 20 28; do
  out=src/fonts/rb_font_$s.c
  npx -y lv_font_conv@1.5.2 --no-compress --no-prefilter --bpp 4 --size $s \
    --font $D/Montserrat-Medium.ttf -r 0x20-0x7F,0xA0-0xFF,0x2022,0x2026,0x2013,0x2014,0x20AC \
    --font $D/FontAwesome5-Solid+Brands+Regular.woff -r $SYMS \
    --format lvgl -o $out --force-fast-kern-format
  python - "$out" <<'PY'
import re, sys
p = sys.argv[1]
s = open(p, encoding="utf-8").read()
s = s.replace('#ifdef LV_LVGL_H_INCLUDE_SIMPLE\n#include "lvgl.h"\n#else\n#include "lvgl/lvgl.h"\n#endif', '#include "lvgl.h"')
s = re.sub(r" \* Opts: .*\n", " * Montserrat Medium (ASCII + Latin-1, e.g. äöüß) + LVGL's FontAwesome symbols.\n * Regenerate with firmware/scripts/gen_fonts.sh.\n", s)
open(p, "w", encoding="utf-8", newline="\n").write(s)
PY
done
