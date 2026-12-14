# Builds the Rust part of the firmware (firmware/display/firmware) as a static library
# for the ESP32-S3 and links it in. Needs the Espressif Rust toolchain: `cargo install
# espup && espup install` (once). PlatformIO builds LVGL itself; Rust only binds to it.
Import("env")  # noqa: F821  (provided by PlatformIO/SCons)

import os
import subprocess
import sys

PROJECT_DIR = env.subst("$PROJECT_DIR")  # noqa: F821
CRATE_DIR = os.path.join(PROJECT_DIR, "display")
TARGET = "xtensa-esp32s3-none-elf"
LIB_DIR = os.path.join(CRATE_DIR, "target", TARGET, "release")

home = os.path.expanduser("~")
clang_bin = os.path.join(home, ".rustup", "toolchains", "esp", "xtensa-esp32-elf-clang", "esp-clang", "bin")
cargo_env = dict(os.environ)
cargo_env.setdefault("LIBCLANG_PATH", os.path.join(clang_bin, "libclang.dll" if os.name == "nt" else "lib"))
cargo_env["PATH"] = clang_bin + os.pathsep + cargo_env.get("PATH", "")
# The C library headers PlatformIO compiles with, for the LVGL bindings.
sysroot = os.path.join(env.subst("$PROJECT_PACKAGES_DIR"), "toolchain-xtensa-esp32s3", "xtensa-esp32s3-elf")  # noqa: F821
if os.path.isdir(sysroot):
    cargo_env.setdefault("RB_XTENSA_SYSROOT", sysroot)

cmd = ["cargo", "+esp", "build", "--release", "-p", "rb-firmware", "--target", TARGET, "-Zbuild-std=core,alloc"]
print("Rust: " + " ".join(cmd))
if subprocess.call(cmd, cwd=CRATE_DIR, env=cargo_env) != 0:
    sys.stderr.write("Building the Rust firmware failed (is the esp toolchain installed? `espup install`)\n")
    env.Exit(1)  # noqa: F821

env.Append(LIBPATH=[LIB_DIR], LIBS=["rb_firmware"])  # noqa: F821
