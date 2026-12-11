#!/bin/bash
# Builds the headless UI renderer and writes screenshots to sim/out/.
set -e
cd "$(dirname "$0")"
LVGL=../.pio/libdeps/freenove_s3_28/lvgl
mkdir -p obj out
if [ ! -f obj/liblvgl.a ]; then
  for f in $(find $LVGL/src -name '*.c'); do
    o=obj/$(echo "$f" | md5sum | cut -c1-12).o
    gcc -O1 -c -DLV_CONF_INCLUDE_SIMPLE -I../include -I$LVGL -I$LVGL/src "$f" -o "$o" &
    while [ "$(jobs -r | wc -l)" -ge 8 ]; do sleep 0.1; done
  done
  wait
  ar rcs obj/liblvgl.a obj/*.o
fi
g++ -std=c++17 -O1 -DLV_CONF_INCLUDE_SIMPLE -Ishim -I../include -I$LVGL -I$LVGL/src sim.cpp ../src/ui.cpp ../src/fonts/*.c obj/liblvgl.a -o obj/sim
for lang in en de; do
  ./obj/sim out/landscape-$lang 1 $lang
  ./obj/sim out/portrait-$lang 0 $lang
done
echo done
