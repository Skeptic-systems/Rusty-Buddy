//! Linux: systemd-logind signals PrepareForSleep / PrepareForShutdown.
//! A "delay" inhibitor lock makes logind wait (up to InhibitDelayMaxSec, 5 s by
//! default) until we have told the display to turn off.

use std::sync::{Arc, Mutex};

use zbus::{
    blocking::{Connection, Proxy},
    zvariant::OwnedFd,
};

use super::{Handler, PowerEvent};

fn manager(conn: &Connection) -> zbus::Result<Proxy<'static>> {
    Proxy::new(conn, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager")
}

fn inhibit(proxy: &Proxy<'_>) -> Option<OwnedFd> {
    proxy
        .call("Inhibit", &("sleep:shutdown", "Rusty Buddy", "Turning the usage display off", "delay"))
        .map_err(|e| log::warn!("logind inhibitor unavailable: {e}"))
        .ok()
}

fn watch(conn: Connection, signal: &'static str, handler: Handler, lock: Arc<Mutex<Option<OwnedFd>>>) {
    std::thread::Builder::new()
        .name(format!("logind {signal}"))
        .spawn(move || {
            let Ok(proxy) = manager(&conn) else { return };
            let Ok(signals) = proxy.receive_signal(signal) else { return };
            for msg in signals {
                let Ok(starting) = msg.body().deserialize::<bool>() else { continue };
                if starting {
                    handler(if signal == "PrepareForSleep" { PowerEvent::Suspend } else { PowerEvent::Shutdown });
                    // Done: release the delay lock so the system can proceed.
                    lock.lock().unwrap_or_else(|e| e.into_inner()).take();
                } else {
                    if signal == "PrepareForSleep" {
                        handler(PowerEvent::Resume);
                    }
                    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                    if guard.is_none() {
                        *guard = inhibit(&proxy);
                    }
                }
            }
        })
        .ok();
}

pub fn spawn(handler: Handler) {
    let conn = match Connection::system() {
        Ok(c) => c,
        Err(e) => {
            log::warn!("no system D-Bus, sleep/shutdown detection disabled: {e}");
            return;
        }
    };
    let lock = Arc::new(Mutex::new(manager(&conn).ok().and_then(|p| inhibit(&p))));
    watch(conn.clone(), "PrepareForSleep", handler.clone(), lock.clone());
    watch(conn, "PrepareForShutdown", handler, lock);
}
