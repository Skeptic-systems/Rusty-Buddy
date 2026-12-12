//! Tray icon and menu. Runs the main-thread event loop (tao), which is what
//! tray icons need on every platform (GTK main loop on Linux, Win32 on Windows).

use std::{
    process::Child,
    sync::{Arc, Mutex, mpsc::Sender},
    time::Duration,
};

use tao::{
    event::{Event, StartCause},
    event_loop::{ControlFlow, EventLoopBuilder},
};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

use crate::{
    config::Language,
    engine::{self, Msg, TraySummary, UiEvent},
    i18n::tr,
    ipc::Request,
    platform::{self, PowerEvent},
};

enum UserEvent {
    Engine(UiEvent),
    Menu(MenuEvent),
    Tray(TrayIconEvent),
}

fn icon() -> Icon {
    let size = 64;
    Icon::from_rgba(crate::icon::buddy_rgba(size), size, size).expect("valid icon")
}

fn build_menu(s: &TraySummary) -> Menu {
    let lang = s.lang;
    let menu = Menu::new();
    for line in &s.provider_lines {
        let _ = menu.append(&MenuItem::new(line, false, None));
    }
    if let Some(cost) = &s.cost_line {
        let _ = menu.append(&MenuItem::new(cost, false, None));
    }
    let _ = menu.append(&MenuItem::new(&s.device_line, false, None));
    if let Some(t) = &s.time_line {
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&MenuItem::new(t, false, None));
        let _ = menu.append(&MenuItem::with_id("time-stop", tr(lang, "Stop timer"), true, None));
    }
    let _ = menu.append(&PredefinedMenuItem::separator());
    if let Some(v) = &s.update {
        let _ = menu.append(&MenuItem::with_id("update", format!("⬆ {} v{v}", tr(lang, "Update available")), true, None));
        let _ = menu.append(&PredefinedMenuItem::separator());
    }
    let _ = menu.append(&MenuItem::with_id("settings", tr(lang, "Settings…"), true, None));
    let _ = menu.append(&MenuItem::with_id("refresh", tr(lang, "Refresh now"), true, None));
    let _ = menu.append(&CheckMenuItem::with_id("display", tr(lang, "Display on"), true, s.display_on, None));
    if s.update.is_none() {
        let _ = menu.append(&MenuItem::with_id("check-update", tr(lang, "Check for updates"), true, None));
    }
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id("quit", tr(lang, "Quit"), true, None));
    menu
}

struct SettingsWindow(Mutex<Option<Child>>);

impl SettingsWindow {
    /// Opens the settings window, optionally on a given tab ("display", "tools", "general").
    fn open(&self, page: Option<&str>) {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(child) = guard.as_mut()
            && matches!(child.try_wait(), Ok(None))
        {
            if page.is_none() {
                return; // already open
            }
            // Reopen on the requested page.
            let _ = child.kill();
            let _ = child.wait();
        }
        let spawn = std::env::current_exe().and_then(|exe| {
            let mut cmd = std::process::Command::new(exe);
            cmd.arg("--settings");
            if let Some(p) = page {
                cmd.args(["--page", p]);
            }
            cmd.spawn()
        });
        match spawn {
            Ok(child) => *guard = Some(child),
            Err(e) => log::warn!("cannot open settings: {e}"),
        }
    }

    fn close(&self) {
        if let Some(mut child) = self.0.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = child.kill();
        }
    }
}

pub fn run(open_settings_now: bool) -> ! {
    #[allow(unused_mut)]
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    // macOS: a menu bar app, no Dock icon.
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        event_loop.set_activation_policy(ActivationPolicy::Accessory);
    }

    let proxy = event_loop.create_proxy();
    let engine: Sender<Msg> = engine::spawn(move |ev| {
        let _ = proxy.send_event(UserEvent::Engine(ev));
    });

    // The handlers must be Sync; tao's proxy is only Send.
    let proxy = Mutex::new(event_loop.create_proxy());
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        if let Ok(p) = proxy.lock() {
            let _ = p.send_event(UserEvent::Menu(e));
        }
    })));
    let proxy = Mutex::new(event_loop.create_proxy());
    TrayIconEvent::set_event_handler(Some(move |e| {
        if let Ok(p) = proxy.lock() {
            let _ = p.send_event(UserEvent::Tray(e));
        }
    }));

    // Sleep/shutdown: block the OS notification until the display got its "off".
    let power_engine = Mutex::new(engine.clone());
    platform::watch_power(Arc::new(move |ev: PowerEvent| {
        let (tx, rx) = std::sync::mpsc::channel();
        let sent = power_engine.lock().map(|e| e.send(Msg::Power(ev, Some(tx))).is_ok()).unwrap_or(false);
        if sent {
            let _ = rx.recv_timeout(Duration::from_secs(2));
        }
    }));

    let settings = SettingsWindow(Mutex::new(None));
    let mut tray: Option<TrayIcon> = None;
    let mut summary = TraySummary {
        lang: Language::En,
        tooltip: "Rusty Buddy".into(),
        provider_lines: vec!["…".into()],
        device_line: String::new(),
        update: None,
        display_on: true,
        cost_line: None,
        time_line: None,
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::NewEvents(StartCause::Init) => {
                // Created after the loop started: required on macOS, harmless elsewhere.
                match TrayIconBuilder::new()
                    .with_tooltip("Rusty Buddy")
                    .with_icon(icon())
                    .with_menu(Box::new(build_menu(&summary)))
                    .with_menu_on_left_click(false)
                    .build()
                {
                    Ok(t) => tray = Some(t),
                    Err(e) => log::error!("tray icon unavailable: {e}"),
                }
                if open_settings_now {
                    settings.open(None);
                }
            }
            Event::UserEvent(UserEvent::Engine(ev)) => match ev {
                UiEvent::Summary(s) => {
                    if let Some(t) = &tray {
                        let _ = t.set_tooltip(Some(&s.tooltip));
                        t.set_menu(Some(Box::new(build_menu(&s))));
                    }
                    summary = s;
                }
                UiEvent::OpenSettings => settings.open(None),
                UiEvent::Exit => {
                    settings.close();
                    tray.take();
                    log::logger().flush();
                    *control_flow = ControlFlow::Exit;
                }
            },
            Event::UserEvent(UserEvent::Menu(e)) => {
                let request = match e.id.as_ref() {
                    "settings" => {
                        settings.open(None);
                        None
                    }
                    "refresh" => Some(Request::Refresh),
                    "display" => Some(Request::SetDisplay { on: !summary.display_on }),
                    "update" => Some(Request::InstallUpdate),
                    "check-update" => Some(Request::CheckUpdate),
                    "time-stop" => Some(Request::TimeStop),
                    "quit" => Some(Request::Quit),
                    _ => None,
                };
                if let Some(r) = request {
                    let _ = engine.send(Msg::Request(r));
                }
            }
            Event::UserEvent(UserEvent::Tray(TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            })) => settings.open(None),
            _ => {}
        }
    })
}
