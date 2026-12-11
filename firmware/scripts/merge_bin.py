# Builds one flashable image (bootloader + partitions + boot_app0 + app) at offset 0x0.
# The desktop app embeds this file and flashes it with espflash, so end users never
# need PlatformIO or the Arduino IDE.
Import("env")  # noqa: F821  (provided by PlatformIO/SCons)

import os
import shutil

PROJECT_DIR = env.subst("$PROJECT_DIR")  # noqa: F821
DIST_DIR = os.path.join(PROJECT_DIR, "dist")


def merge_bin(source, target, env):
    build_dir = env.subst("$BUILD_DIR")
    merged = os.path.join(build_dir, "rusty-buddy-fw.bin")
    images = []
    for offset, image in env.get("FLASH_EXTRA_IMAGES", []):
        images += [env.subst(offset), env.subst(image)]
    images += [env.subst("$ESP32_APP_OFFSET"), target[0].get_abspath()]
    cmd = [
        '"$PYTHONEXE"', '"$OBJCOPY"', "--chip", "esp32s3", "merge_bin",
        "-o", '"%s"' % merged,
        "--flash_mode", "keep", "--flash_freq", "keep", "--flash_size", "keep",
    ] + ['"%s"' % i if not i.startswith("0x") else i for i in images]
    env.Execute(" ".join(cmd))
    os.makedirs(DIST_DIR, exist_ok=True)
    shutil.copyfile(merged, os.path.join(DIST_DIR, "rusty-buddy-fw.bin"))
    print("Merged firmware image: dist/rusty-buddy-fw.bin")


env.AddPostAction("$BUILD_DIR/${PROGNAME}.bin", merge_bin)  # noqa: F821
