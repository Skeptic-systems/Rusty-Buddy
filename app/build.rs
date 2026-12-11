// Build script:
// - embeds the merged display firmware (firmware/dist/rusty-buddy-fw.bin) if it was built,
//   so the app can flash the display without any extra tools;
// - gives the Windows .exe its icon and version info.

use std::{env, fs, path::PathBuf};

#[allow(dead_code)]
mod icon {
    include!("src/icon.rs");
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let root = manifest.parent().unwrap().to_path_buf();

    // ---- firmware -----------------------------------------------------------
    let fw_bin = env::var_os("RUSTY_BUDDY_FIRMWARE")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("firmware/dist/rusty-buddy-fw.bin"));
    let fw_version_h = root.join("firmware/src/version.h");
    println!("cargo:rerun-if-env-changed=RUSTY_BUDDY_FIRMWARE");
    println!("cargo:rerun-if-changed={}", fw_bin.display());
    println!("cargo:rerun-if-changed={}", fw_version_h.display());

    let fw_version = fs::read_to_string(&fw_version_h)
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|l| l.trim().strip_prefix("#define FW_VERSION"))
                .map(|v| v.trim().trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "0.0.0".into());
    println!("cargo:rustc-env=RB_FIRMWARE_VERSION={fw_version}");

    let target = out.join("firmware.bin");
    match fs::read(&fw_bin) {
        Ok(bytes) if bytes.len() > 64 * 1024 => {
            fs::write(&target, bytes).unwrap();
            println!("cargo:rustc-cfg=has_firmware");
        }
        _ => {
            fs::write(&target, []).unwrap();
            println!(
                "cargo:warning=No firmware image at {} - the app will not be able to flash the display. Build it with `pio run` in firmware/.",
                fw_bin.display()
            );
        }
    }
    println!("cargo:rustc-check-cfg=cfg(has_firmware)");

    // ---- windows resources --------------------------------------------------
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let ico_path = out.join("rusty-buddy.ico");
        let mut frames = Vec::new();
        for size in [16u32, 24, 32, 48, 64, 128, 256] {
            let rgba = icon::buddy_rgba(size);
            frames.push(image::codecs::ico::IcoFrame::as_png(&rgba, size, size, image::ExtendedColorType::Rgba8).unwrap());
        }
        let file = fs::File::create(&ico_path).unwrap();
        image::codecs::ico::IcoEncoder::new(file).encode_images(&frames).unwrap();

        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().unwrap());
        res.set("ProductName", "Rusty Buddy");
        res.set("FileDescription", "Rusty Buddy");
        res.set("CompanyName", "Skeptic Systems");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed Windows resources: {e}");
        }
    }
}
