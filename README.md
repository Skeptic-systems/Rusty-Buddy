<h1 align="center">Rusty Buddy</h1>

<p align="center">A small desk display that shows how much of your Claude Code and Codex limits you have left.</p>

<p align="center">
  <img src="docs/hero.png" alt="The Rusty Buddy display: fuel prices, the usage dashboard and a station map" width="820">
</p>

<p align="center">
  <a href="https://github.com/Skeptic-systems/Rusty-Buddy/releases/latest">Download</a> ·
  <a href="docs/DETAILS.md">Details</a> ·
  <a href="docs/DETAILS.md#serial-protocol">Protocol</a>
</p>

## What it does

- **Usage at a glance.** It shows the 5-hour and weekly windows for Claude Code and Codex, with reset countdowns. A little robot buddy sweats as you get close to a limit.
- **Zero tokens.** The app reuses the logins your tools already have and asks the same usage endpoints that `/usage` and `/status` use. Polling never sends a model request.
- **Costs.** It totals your local session logs and estimates what the same usage would cost through the API, per day and per model.
- **Fuel prices.** You see the cheapest petrol and diesel near you (Germany), with a 24-hour trend. Tap a station and the display draws a sketch map of where it is. There is no account and no API key.
- **Time tracking.** Pick a customer on the display and tap the big button to start and stop. Customers (with hand-drawn icons), corrections and billing live in the settings window. Claude Code and Codex can read and run it too, through the built-in MCP server.
- **Live view.** The settings window can mirror the display in real time, and a click on the picture taps the display.
- **Plays nice.** The display sleeps with your PC, the app updates itself, and the app flashes the firmware for you. No drivers are needed.

## Hardware

- Freenove ESP32-S3 Display (FNK0104B), 2.8" 240×320 IPS with capacitive touch
- A USB-C cable to your PC (Windows, Linux or macOS)

## Setup

1. Download the app for your system from the [latest release](https://github.com/Skeptic-systems/Rusty-Buddy/releases/latest) and start it.
2. Plug in the display. The settings window opens and offers **Set up display**. One click flashes the firmware over USB, with no IDE and no BOOT button.
3. Close the window. Rusty Buddy keeps running in the tray, finds Claude Code and Codex on its own, and starts with your system.

For fuel prices, open **Settings → Fuel** and type your address.

## Building

```sh
cargo build --release              # the desktop app, with the firmware embedded
cd firmware && pio run             # the display firmware (Rust, built and linked by PlatformIO)
```

The [details](docs/DETAILS.md) cover how it works, the Linux notes, releases, file locations and the serial protocol.
