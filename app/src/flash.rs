//! Flashes the display firmware that is embedded in this binary.
//!
//! The ESP32-S3's built-in USB-Serial-JTAG can be put into download mode over
//! USB, so no buttons and no extra tools are needed. espflash does the work.

use anyhow::{Context, bail};
use espflash::{
    connection::{Connection, ResetAfterOperation, ResetBeforeOperation},
    flasher::Flasher,
    target::{Chip, ProgressCallbacks},
};
use serialport::{FlowControl, SerialPortType, UsbPortInfo};

static IMAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/firmware.bin"));

pub fn embedded_image() -> Option<&'static [u8]> {
    (!IMAGE.is_empty()).then_some(IMAGE)
}

pub fn embedded_version() -> Option<&'static str> {
    embedded_image().map(|_| env!("RB_FIRMWARE_VERSION"))
}

/// True if `device` is older than the firmware this app carries.
pub fn is_outdated(device: &str) -> bool {
    match (embedded_version().and_then(|v| semver::Version::parse(v).ok()), semver::Version::parse(device)) {
        (Some(ours), Ok(theirs)) => theirs < ours,
        _ => false,
    }
}

struct Progress<'a> {
    total: usize,
    report: &'a mut dyn FnMut(f32, &str),
}

impl ProgressCallbacks for Progress<'_> {
    fn init(&mut self, _addr: u32, total: usize) {
        self.total = total.max(1);
        (self.report)(0.0, "writing");
    }
    fn update(&mut self, current: usize) {
        (self.report)(current as f32 / self.total as f32, "writing");
    }
    fn verifying(&mut self) {
        (self.report)(1.0, "verifying");
    }
    fn finish(&mut self, _skipped: bool) {
        (self.report)(1.0, "done");
    }
}

pub fn flash(port_name: &str, report: &mut dyn FnMut(f32, &str)) -> anyhow::Result<()> {
    let Some(image) = embedded_image() else {
        bail!("this build carries no display firmware");
    };
    let usb = serialport::available_ports()?
        .into_iter()
        .find(|p| p.port_name == port_name)
        .and_then(|p| match p.port_type {
            SerialPortType::UsbPort(info) => Some(info),
            _ => None,
        })
        .unwrap_or(UsbPortInfo { vid: 0, pid: 0, serial_number: None, manufacturer: None, product: None });

    report(0.0, "connecting");
    // Windows can take a moment to release a port that was just closed ("access denied").
    let mut tries = 0;
    let serial = loop {
        match serialport::new(port_name, 115_200).flow_control(FlowControl::None).open_native() {
            Ok(s) => break s,
            Err(_) if tries < 10 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            Err(e) => return Err(e).with_context(|| format!("open {port_name}")),
        }
    };
    let connection = Connection::new(
        serial,
        usb,
        ResetAfterOperation::HardReset,
        ResetBeforeOperation::DefaultReset,
        115_200,
    );
    let mut flasher = Flasher::connect(connection, true, true, true, Some(Chip::Esp32s3), None)
        .context("could not put the display into download mode (hold BOOT while plugging it in and retry)")?;
    let mut progress = Progress { total: 1, report };
    flasher.write_bin_to_flash(0, image, &mut progress).context("writing firmware failed")?;
    flasher.connection().reset_after(true, Chip::Esp32s3).context("restart after flashing")?;
    Ok(())
}
