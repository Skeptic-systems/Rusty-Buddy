//! "Download, run, done": on first start the app copies itself into a per-user
//! location, adds a Start menu / application launcher entry and enables autostart.
//! No admin rights, no installer framework.

use std::path::{Path, PathBuf};

use anyhow::Context;

pub const APP_NAME: &str = "Rusty Buddy";

/// Binaries straight out of `cargo build`.
pub fn is_dev_build(exe: &Path) -> bool {
    let s = exe.to_string_lossy().replace('\\', "/");
    s.contains("/target/debug/") || s.contains("/target/release/")
}

/// Dev builds and explicitly portable runs are never moved.
pub fn is_portable(exe: &Path) -> bool {
    is_dev_build(exe)
        || std::env::var_os("RUSTY_BUDDY_PORTABLE").is_some()
        || std::env::args().any(|a| a == "--portable")
}

/// Running from a Flatpak bundle.
pub fn is_flatpak() -> bool {
    std::env::var_os("FLATPAK_ID").is_some()
}

/// Installed by the system package manager (.deb / .rpm put us into /usr/bin).
pub fn is_system_package(exe: &Path) -> bool {
    cfg!(target_os = "linux") && (exe.starts_with("/usr/") || exe.starts_with("/opt/"))
}

/// Installed with the .msi (it owns the Start menu entry and the uninstaller).
pub fn is_msi() -> bool {
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Rusty Buddy")
            .and_then(|k| k.get_value::<String, _>("installed_by"))
            .is_ok_and(|v| v == "msi")
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Updates arrive through the package manager (Flatpak, deb, rpm), not through us.
pub fn updates_externally() -> bool {
    is_flatpak() || std::env::current_exe().is_ok_and(|e| is_system_package(&e))
}

pub fn install_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
        Some(base.join("Programs").join(APP_NAME).join("rusty-buddy.exe"))
    }
    #[cfg(target_os = "linux")]
    {
        Some(crate::paths::home().join(".local/bin/rusty-buddy"))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

/// The path autostart and launchers should point at.
pub fn launch_path() -> PathBuf {
    #[cfg(target_os = "linux")]
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return PathBuf::from(appimage);
    }
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("rusty-buddy"))
}

/// Copies the running binary into the install location if it runs from
/// somewhere else (e.g. Downloads). Returns the installed path when the caller
/// should relaunch from there and exit.
pub fn ensure_installed() -> anyhow::Result<Option<PathBuf>> {
    let exe = std::env::current_exe()?;
    if is_portable(&exe) || is_flatpak() || is_system_package(&exe) {
        // Packages bring their own launcher; nothing to copy.
        return Ok(None);
    }
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPIMAGE").is_some() {
        write_launcher(&launch_path())?;
        return Ok(None);
    }
    let Some(target) = install_path() else { return Ok(None) };
    let same = match (exe.canonicalize(), target.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if same {
        if !is_msi() {
            write_launcher(&target)?;
        }
        return Ok(None);
    }
    std::fs::create_dir_all(target.parent().context("install dir")?)?;
    // An older installed copy may be running (it would hold the single-instance lock).
    let _ = crate::ipc::send(&crate::ipc::Request::Quit);
    let mut copied = false;
    for _ in 0..20 {
        if std::fs::copy(&exe, &target).is_ok() {
            copied = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    anyhow::ensure!(copied, "could not copy the app to {}", target.display());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755))?;
    }
    write_launcher(&target)?;
    log::info!("installed to {}", target.display());
    Ok(Some(target))
}

#[cfg(windows)]
fn start_menu_shortcut() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from)?;
    Some(appdata.join("Microsoft/Windows/Start Menu/Programs").join(format!("{APP_NAME}.lnk")))
}

#[cfg(windows)]
fn write_launcher(target: &Path) -> anyhow::Result<()> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    if let Some(lnk) = start_menu_shortcut()
        && !lnk.exists()
    {
        let ps = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Description='{}';$s.Save()",
            lnk.display().to_string().replace('\'', "''"),
            target.display().to_string().replace('\'', "''"),
            target.parent().unwrap_or(target).display().to_string().replace('\'', "''"),
            APP_NAME,
        );
        let _ = crate::providers::hidden_command("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
            .status();
    }

    // "Apps & features" entry so it can be removed like any other app.
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\RustyBuddy")?;
    let exe = target.display().to_string();
    key.set_value("DisplayName", &APP_NAME)?;
    key.set_value("DisplayVersion", &env!("CARGO_PKG_VERSION"))?;
    key.set_value("Publisher", &"Skeptic Systems")?;
    key.set_value("DisplayIcon", &exe)?;
    key.set_value("InstallLocation", &target.parent().unwrap_or(target).display().to_string())?;
    key.set_value("UninstallString", &format!("\"{exe}\" --uninstall"))?;
    key.set_value("NoModify", &1u32)?;
    key.set_value("NoRepair", &1u32)?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn icon_path() -> PathBuf {
    crate::paths::home().join(".local/share/icons/hicolor/256x256/apps/rusty-buddy.png")
}

#[cfg(target_os = "linux")]
fn desktop_file() -> PathBuf {
    crate::paths::home().join(".local/share/applications/rusty-buddy.desktop")
}

#[cfg(target_os = "linux")]
fn write_launcher(target: &Path) -> anyhow::Result<()> {
    let icon = icon_path();
    if let Some(dir) = icon.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let rgba = crate::icon::buddy_rgba(256);
    image::save_buffer(&icon, &rgba, 256, 256, image::ExtendedColorType::Rgba8)?;
    let desktop = desktop_file();
    if let Some(dir) = desktop.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(
        &desktop,
        format!(
            "[Desktop Entry]\nType=Application\nName={APP_NAME}\nComment=AI usage on your desk display\nExec=\"{}\"\nIcon={}\nTerminal=false\nCategories=Utility;\n",
            target.display(),
            icon.display()
        ),
    )?;
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn write_launcher(_target: &Path) -> anyhow::Result<()> {
    Ok(())
}

fn autolaunch() -> anyhow::Result<auto_launch::AutoLaunch> {
    let path = launch_path();
    Ok(auto_launch::AutoLaunchBuilder::new()
        .set_app_name(APP_NAME)
        .set_app_path(&path.to_string_lossy())
        .set_args(&["--autostart"])
        .build()?)
}

/// Flatpak: the autostart entry must start the app through `flatpak run`, and it
/// lives in the host's ~/.config/autostart (exposed to the sandbox), not in the
/// sandbox's own config dir.
fn set_flatpak_autostart(enabled: bool) -> anyhow::Result<()> {
    let id = std::env::var("FLATPAK_ID").unwrap_or_default();
    let file = crate::paths::home().join(".config/autostart").join(format!("{id}.desktop"));
    if enabled {
        std::fs::create_dir_all(file.parent().context("autostart dir")?)?;
        std::fs::write(
            &file,
            format!(
                "[Desktop Entry]\nType=Application\nName={APP_NAME}\nExec=flatpak run {id} --autostart\nIcon={id}\nX-Flatpak={id}\nTerminal=false\n"
            ),
        )?;
    } else if file.exists() {
        std::fs::remove_file(file)?;
    }
    Ok(())
}

pub fn set_autostart(enabled: bool) -> anyhow::Result<()> {
    if is_dev_build(&std::env::current_exe()?) {
        // Never register a cargo build output for autostart.
        return Ok(());
    }
    if is_flatpak() {
        return set_flatpak_autostart(enabled);
    }
    let al = autolaunch()?;
    if enabled {
        // Re-register every time: the path may have changed since (update, move).
        let _ = al.disable();
        al.enable()?;
    } else if al.is_enabled().unwrap_or(false) {
        al.disable()?;
    }
    Ok(())
}

pub fn uninstall() -> anyhow::Result<()> {
    let _ = crate::ipc::send(&crate::ipc::Request::Quit);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let _ = set_autostart(false);
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        if let Some(lnk) = start_menu_shortcut() {
            let _ = std::fs::remove_file(lnk);
        }
        let _ = RegKey::predef(HKEY_CURRENT_USER)
            .delete_subkey_all(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\RustyBuddy");
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::fs::remove_file(desktop_file());
        let _ = std::fs::remove_file(icon_path());
    }
    let exe = std::env::current_exe()?;
    if install_path().is_some_and(|p| p == exe) {
        self_replace::self_delete()?;
    }
    Ok(())
}

/// Linux: lets the logged-in user open the display's serial port without being
/// in the `dialout`/`uucp` group. Asks for the admin password through polkit.
#[cfg(target_os = "linux")]
pub fn install_udev_rule() -> anyhow::Result<()> {
    // uaccess: the logged-in user may open the port. ID_MM_DEVICE_IGNORE: ModemManager
    // must not probe it with AT commands (that confuses the board for several seconds).
    let rule = r#"SUBSYSTEM=="tty", ATTRS{idVendor}=="303a", MODE="0660", TAG+="uaccess", ENV{ID_MM_DEVICE_IGNORE}="1""#;
    let script = format!(
        "printf '%s\\n' '{rule}' > /etc/udev/rules.d/70-rusty-buddy.rules && udevadm control --reload-rules && udevadm trigger --subsystem-match=tty"
    );
    // Inside a Flatpak, pkexec has to run on the host.
    let mut cmd = if is_flatpak() {
        let mut c = std::process::Command::new("flatpak-spawn");
        c.args(["--host", "pkexec"]);
        c
    } else {
        std::process::Command::new("pkexec")
    };
    let status = cmd
        .args(["sh", "-c", &script])
        .status()
        .context("pkexec is not available; add yourself to the dialout group instead")?;
    anyhow::ensure!(status.success(), "permission was not granted");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub fn install_udev_rule() -> anyhow::Result<()> {
    Ok(())
}
