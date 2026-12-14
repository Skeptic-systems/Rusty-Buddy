//! The Rusty Buddy display in Rust: protocol, state and the LVGL user interface.
//! Runs on the ESP32-S3 (linked into the firmware) and on the PC (the simulator).
#![cfg_attr(not(test), no_std)]
// LVGL objects are raw pointers owned by LVGL; the helpers take them as handles.
#![allow(
    clippy::too_many_arguments,
    clippy::not_unsafe_ptr_arg_deref,
    clippy::missing_safety_doc,
    clippy::approx_constant,
    clippy::new_without_default,
    clippy::needless_range_loop,
    clippy::needless_late_init,
    clippy::unnecessary_cast
)]

extern crate alloc;

pub mod api;
pub mod app;
pub mod buddy;
pub mod costs;
pub mod detail;
pub mod fuel;
pub mod home;
pub mod launcher;
pub mod lv;
pub mod map;
pub mod pal;
pub mod proto;
pub mod setup;
pub mod state;
pub mod strings;
pub mod time;
pub mod widgets;
