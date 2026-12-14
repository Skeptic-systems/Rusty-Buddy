use std::{env, path::PathBuf};

fn main() {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let fw = here.parent().unwrap().parent().unwrap().to_path_buf();
    let lvgl = fw.join("lvgl");
    let conf = fw.join("include");
    let target = env::var("TARGET").unwrap();
    let xtensa = target.starts_with("xtensa");
    println!(
        "cargo:rerun-if-changed={}",
        conf.join("lv_conf.h").display()
    );
    println!("cargo:rerun-if-changed=wrapper.h");
    println!("cargo:rerun-if-changed=bitfields.c");
    println!("cargo::rustc-check-cfg=cfg(msvc_bitfields)");

    // The firmware build (PlatformIO) compiles LVGL for the ESP32 itself.
    if !xtensa {
        // MSVC treats enum bitfields as signed: LVGL's two-bit `side` of the line mask
        // then reads TOP/BOTTOM as -2/-1 and slanted lines are not drawn. Build a copy
        // of the sources with that one field made unsigned.
        let lvgl = if target.contains("msvc") {
            patched_copy(&lvgl)
        } else {
            lvgl.clone()
        };
        let mut b = cc::Build::new();
        b.include(&lvgl)
            .include(&conf)
            .define("LV_CONF_INCLUDE_SIMPLE", None)
            .warnings(false)
            .opt_level(2);
        if target.contains("msvc") {
            b.flag("/std:c11").flag("/experimental:c11atomics");
            b.file(here.join("bitfields.c"));
            println!("cargo:rustc-cfg=msvc_bitfields");
        }
        let mut n = 0;
        collect(&lvgl.join("src"), &mut |p| {
            b.file(p);
            n += 1;
        });
        assert!(
            n > 100,
            "LVGL sources missing: run `git submodule update --init firmware/lvgl`"
        );
        // cl.exe now and then quits with "exit code 2" and no message (a scanner holding
        // a fresh object file); a second run goes through.
        let mut tries = 0;
        while let Err(e) = b.try_compile("lvgl") {
            tries += 1;
            assert!(tries < 3, "compiling LVGL failed: {e}");
            println!("cargo:warning=compiling LVGL failed, trying again: {e}");
        }
    }

    let mut clang = vec![
        format!("-I{}", lvgl.display()),
        format!("-I{}", conf.display()),
        "-DLV_CONF_INCLUDE_SIMPLE".to_string(),
    ];
    clang.push(if xtensa {
        "--target=xtensa-esp32s3-elf".into()
    } else {
        format!("--target={target}")
    });
    // For the ESP32 the C library headers come from the GCC toolchain PlatformIO builds
    // the firmware with (or the one espup installed); RB_XTENSA_SYSROOT overrides.
    if xtensa {
        println!("cargo:rerun-if-env-changed=RB_XTENSA_SYSROOT");
        let home = PathBuf::from(
            env::var("USERPROFILE")
                .or_else(|_| env::var("HOME"))
                .unwrap_or_default(),
        );
        let sysroot = env::var("RB_XTENSA_SYSROOT")
            .map(PathBuf::from)
            .ok()
            .into_iter()
            .chain([
                home.join(".platformio/packages/toolchain-xtensa-esp32s3/xtensa-esp32s3-elf"),
                home.join(".rustup/toolchains/esp/xtensa-esp-elf/xtensa-esp-elf"),
            ]);
        let sysroot = sysroot
            .into_iter()
            .find(|p| p.join("include/stdint.h").exists())
            .expect("no xtensa C headers found: install PlatformIO's esp32 platform or set RB_XTENSA_SYSROOT");
        clang.push("-isystem".into());
        clang.push(sysroot.join("include").display().to_string());
    }
    // libclang does not find the MSVC / Windows SDK headers on its own; take the
    // INCLUDE list cc found for the C compiler.
    if target.contains("msvc") {
        let tool = cc::Build::new().get_compiler();
        for (k, v) in tool.get_envs() {
            if k.eq_ignore_ascii_case("INCLUDE") {
                for dir in env::split_paths(v).filter(|d| !d.as_os_str().is_empty()) {
                    clang.push("-isystem".into());
                    clang.push(dir.display().to_string());
                }
            }
        }
    }
    let bindings = bindgen::Builder::default()
        .header(here.join("wrapper.h").display().to_string())
        .clang_args(&clang)
        .use_core()
        .ctypes_prefix("core::ffi")
        .allowlist_function("lv_.*")
        .allowlist_type("_?lv_.*")
        .allowlist_var("lv_.*|LV_.*")
        .layout_tests(false)
        .derive_default(true)
        .prepend_enum_name(false)
        .generate()
        .expect("bindgen failed (is LIBCLANG_PATH set? see firmware/display/README.md)");
    bindings
        .write_to_file(PathBuf::from(env::var("OUT_DIR").unwrap()).join("bindings.rs"))
        .unwrap();
}

/// A copy of the LVGL sources in OUT_DIR with the MSVC fix applied (see above).
fn patched_copy(lvgl: &std::path::Path) -> PathBuf {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("lvgl");
    copy_dir(lvgl, &out, &["src", "lvgl.h", "lv_version.h"]);
    let f = out.join("src/draw/sw/lv_draw_sw_mask_private.h");
    let text = std::fs::read_to_string(&f).unwrap();
    let fixed = text.replace("lv_draw_sw_mask_line_side_t side : 2;", "uint8_t side : 2;");
    assert!(
        fixed != text,
        "LVGL changed: check the MSVC bitfield fix in lvgl-sys/build.rs"
    );
    std::fs::write(&f, fixed).unwrap();
    out
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path, only: &[&str]) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let name = e.file_name();
        if !only.is_empty() && !only.iter().any(|o| name == *o) {
            continue;
        }
        let (src, dst) = (e.path(), to.join(&name));
        if src.is_dir() {
            copy_dir(&src, &dst, &[]);
        } else if std::fs::read(&dst).ok() != std::fs::read(&src).ok() {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

fn collect(dir: &std::path::Path, f: &mut dyn FnMut(PathBuf)) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, f);
        } else if p.extension().is_some_and(|x| x == "c") {
            f(p);
        }
    }
}
