//! OS power notifications: sleep, wake, shutdown and monitor on/off.
//!
//! Handlers for `Suspend` and `Shutdown` run synchronously: the OS waits until
//! the handler returns, which gives us time to switch the display off first.

use std::sync::Arc;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Monitor events only exist on Windows so far.
#[cfg_attr(not(windows), allow(dead_code))]
pub enum PowerEvent {
    Suspend,
    Resume,
    Shutdown,
    MonitorOff,
    MonitorOn,
}

pub type Handler = Arc<dyn Fn(PowerEvent) + Send + Sync>;

pub fn watch_power(handler: Handler) {
    #[cfg(windows)]
    windows::spawn(handler.clone());
    #[cfg(target_os = "linux")]
    linux::spawn(handler.clone());

    // SIGTERM/SIGINT (logout, `systemctl poweroff`, Ctrl+C in a terminal).
    let h = handler;
    let _ = ctrlc::set_handler(move || {
        h(PowerEvent::Shutdown);
        std::process::exit(0);
    });
}
