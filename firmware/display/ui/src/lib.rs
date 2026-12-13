//! The Rusty Buddy display in Rust: protocol, state and the LVGL user interface.
//! Runs on the ESP32-S3 (linked into the firmware) and on the PC (the simulator).
#![no_std]
#![allow(clippy::too_many_arguments)]

extern crate alloc;

pub mod lv;
pub mod state;
pub mod strings;
