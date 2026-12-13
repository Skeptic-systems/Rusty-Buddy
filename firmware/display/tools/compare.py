"""Compares the Rust simulator's shots with the C++ ones: prints how many pixels differ
per shot and writes side-by-side PNGs (C++ | Rust | difference) for a look.
  python compare.py <cpp_dir> <rust_dir> <prefix> <out_dir>"""
import os
import sys

from PIL import Image, ImageChops

cpp, rust, prefix, out = sys.argv[1:5]
os.makedirs(out, exist_ok=True)
for name in sorted(os.listdir(rust)):
    if not (name.startswith(prefix) and name.endswith(".ppm")):
        continue
    a_path = os.path.join(cpp, name)
    if not os.path.exists(a_path):
        print(f"{name}: no C++ shot")
        continue
    a = Image.open(a_path).convert("RGB")
    b = Image.open(os.path.join(rust, name)).convert("RGB")
    diff = ImageChops.difference(a, b)
    mask = diff.convert("L").point(lambda v: 255 if v > 24 else 0)
    n = sum(1 for v in mask.getdata() if v)
    total = a.width * a.height
    print(f"{name[len(prefix):]:28s} {n:6d} px differ ({100 * n / total:5.2f} %)")
    sheet = Image.new("RGB", (a.width * 3 + 8, a.height), (255, 0, 255))
    sheet.paste(a, (0, 0))
    sheet.paste(b, (a.width + 4, 0))
    red = Image.new("RGB", a.size, (255, 40, 40))
    sheet.paste(Image.composite(red, a.point(lambda v: v // 3), mask), (2 * a.width + 8, 0))
    sheet.save(os.path.join(out, name.replace(".ppm", ".png")))
