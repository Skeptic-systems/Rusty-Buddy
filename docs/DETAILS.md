# Rusty Buddy: details

The reference behind the [README](../README.md): how the app reads your usage, what the display does, how to build and release, and the serial protocol.

## How it works

```
┌────────────── PC ──────────────┐   USB serial (JSON lines)    ┌──── display ────┐
│ rusty-buddy (tray)             │ ───────────────────────────▶ │ LVGL dashboard  │
│  ├ Claude: ~/.claude login     │   state / ping / power / cfg │ buddy face      │
│  ├ Codex:  ~/.codex login      │ ◀─────────────────────────── │ touch: details, │
│  ├ power: sleep/shutdown/      │   hello / refresh            │ refresh         │
│  │        monitor off          │                              └─────────────────┘
│  └ settings window (egui)      │
└────────────────────────────────┘
```

- **Detection.** The app looks for an installed Claude Code (`~/.claude/.credentials.json`, `$CLAUDE_CONFIG_DIR`, or `claude` on `PATH`) and Codex (`~/.codex/auth.json`, `$CODEX_HOME`, or `codex` on `PATH`). There is nothing to configure. The display and the tray menu only show the tools you are signed in to: if Codex is installed but you never ran `codex login`, only Claude shows up (and the other way round). If neither has a login, both are shown with *Not signed in*.
- **Reading usage.** It reuses the logins those tools already have and asks the same usage endpoints the tools use for `/usage` and `/status`. It never sends a model request, so polling costs no tokens.
  - **Claude:** `api.anthropic.com/api/oauth/usage`. Claude Code renews its login only while it runs. If the token has expired, Rusty Buddy renews it the same way Claude Code does and writes it back to the same file. It re-reads the file first, so a renewal that Claude Code did in the meantime always wins.
  - **Codex:** `chatgpt.com/backend-api/wham/usage`. If that token has expired, the app asks the installed Codex CLI through `codex app-server`, which renews the login itself.
  - **Errors:** after a rate limit (HTTP 429) the app waits as long as the server asks (`Retry-After`), otherwise it backs off; after a network error it retries sooner. The display keeps showing the last good numbers, with a red dot. Other tools that poll the same endpoint (for example codex-minibar) share Claude's rate limit, so running both makes 429s more likely.
- **Costs.** Claude Code and Codex log every request with its token counts (`~/.claude/projects/**/*.jsonl`, `~/.codex/sessions/**/*.jsonl`). The app adds them up per day and model and prices them with [LiteLLM's public price list](https://github.com/BerriAI/litellm/blob/main/model_prices_and_context_window.json), fetched once a day, with a built-in table as fallback. The result is what the same usage would cost through the API; with a subscription you pay a flat fee. Only the bytes appended since the last scan are read, so a rescan takes milliseconds. Nothing leaves the PC except the request for the public price list.
- **Display power.** The display turns off when:
  - the PC goes to sleep or shuts down (Windows: `WM_POWERBROADCAST` and `WM_ENDSESSION`; Linux: logind `PrepareForSleep` and `PrepareForShutdown` with a delay inhibitor);
  - the monitors turn off (optional, off by default, Windows);
  - quiet hours start (optional);
  - you switch it off in the tray menu.

  Otherwise it stays on as long as it is plugged into a running PC, even while the app is closed or updating (the status line then says so). The display also watches the USB connection itself: when the PC stops talking on USB (off or asleep while the port still has power), it turns its backlight off, and it turns on again when the PC comes back. While the display is dark, a tap shows it for 20 seconds.
- **Install, autostart, update.** Every release has these downloads:
  - Windows: the `.msi` installer, or the portable `.exe`. Run the `.exe` once from anywhere and it installs itself to `%LOCALAPPDATA%\Programs\Rusty Buddy` with a Start menu entry and an "Apps & features" entry.
  - Linux: a `.flatpak`, a `.deb` (Debian, Ubuntu, Mint), an `.rpm` (Fedora, openSUSE), or the plain binary, which installs itself to `~/.local/bin` with a `.desktop` file. The `.deb` and `.rpm` also install the USB permission rule for the display.
  - macOS: the plain binary `rusty-buddy-macos-aarch64`. It is not signed, so clear the download flag once and start it from the Terminal: `xattr -d com.apple.quarantine rusty-buddy-macos-aarch64 && chmod +x rusty-buddy-macos-aarch64 && ./rusty-buddy-macos-aarch64`. It runs from where you put it, shows up in the menu bar (no Dock icon) and registers a LaunchAgent for autostart.

  Autostart is turned on by default; **Settings → General → Autostart** turns it off. Every 6 hours the app checks GitHub Releases. When a new version is out it shows *Update available* in a notification, in the tray menu and in the settings window. The `.exe`, `.msi` and plain binary install it with one click, after checking its SHA-256. Flatpak, `.deb` and `.rpm` installs open the release page instead, so you update them with your package manager.
- **Firmware.** The display firmware is built into the app. When you plug in an ESP32-S3 that does not run Rusty Buddy yet, the settings window opens by itself on first setup and offers **Set up display**: one click, through the chip's own USB. You don't need the Arduino IDE, PlatformIO or the BOOT button. Newer firmware that comes with an app update is installed automatically.
- **Drivers.** None needed. The ESP32-S3 talks through its built-in USB serial port (USB CDC), which Windows 10/11 (`usbser.sys`), Linux (`cdc_acm`) and macOS support out of the box. On Linux the only extra step is permission to open the port; the app handles that (see below).
- **Language.** Everything is English by default. The settings window has German as an option; the display follows the app.
- **Look.** The settings window follows the system's light or dark mode and starts dark when the system does not say. **General → Appearance** fixes it to light or dark.

## Using it

1. Download the package for your system from the [latest release](https://github.com/Skeptic-systems/Rusty-Buddy/releases/latest) and install it (or run the plain binary).
2. Plug the display in. On first start the settings window opens with a three-step guide: plug in, install, find your AI tools. If the display still runs its factory firmware, click **Set up display**.
3. Close the window. The app keeps running in the tray. The tray menu shows your usage and costs at a glance; the display shows them in full.

The settings window holds settings only: **Display** (connection, live view, brightness, orientation, power, touch debug), **AI tools** (which tools to track, how often), **Fuel** (your place, radius and petrol type), **Time** (customers, times, bills, AI access) and **General** (language, autostart, updates). The **Display** tab also holds the theme picker. 

Themes colour the display and the settings window together and pick the mascot: **Rusty** (warm brown, the robot), **Claude** (black and Claude orange, Claude's limits in big numbers, a pixel critter, the reset countdown and today's costs; Claude only), **Terminal** (the same for Codex in green phosphor, with a terminal face), **Volt** (every limit drawn as a battery, a battery mascot), **Synthwave** (violet and pink, a cyan robot) and **Panda** (light, a lined notebook page, a panda). Themes need display firmware 0.3.0.

`rusty-buddy --costs` prints the cost breakdown per model in a terminal.

**Live view:** under **Settings → Display → Live view**, the *Live bridge* switch shows what the display shows right now, updated as it changes. Click the picture to tap the display from your desk. The display only sends its picture while the settings window shows it (it renews the request every few seconds).

On the display:
- **Looking for the app:** until the app answers, the buddy looks left and right for it. A brand-new display that finds no app after a few seconds shows where to get it, as a link and a QR code. **OK, done!** goes back to searching. When the app answers, the buddy cheers *Found you!* and the dashboard appears.
- **Home:** one card per tool. The ring shows the 5-hour window, the bar shows the weekly window, and the text below says when it resets. By default they show what is left of each limit; **Settings → Display → Gauges** switches them to what is used. Either way they turn green, yellow (from 60 % used) or red (from 85 % used) as the limit fills. The buddy shows how close you are to your limits: the light on its antenna is green when all is well, red and with a sweat drop near a limit, grey while it sleeps. It flashes when fresh data arrives, the buddy cheers when a limit resets and hops when you tap it.
- **Apps:** the apps button (four squares) at the bottom right of each app shows all apps on the display: **Usage**, **Fuel** and **Time**. Swiping up from the bottom edge works too. The display always starts in Usage. Tap an app to open it; the arrow button at the bottom (or a swipe down) goes back to the one you came from.
- **Fuel:** fuel prices around your place (Germany only). Two tiles show the cheapest Super and Diesel price right now, each with a sketched curve of the last 24 hours; tap a tile to sort the stations by that fuel. The list shows each station's short name, distance and both prices, and the cheapest price is circled. The chart button at the bottom right opens the 24-hour trend with the time each price was lowest. Tap a station to see where it is: a sketch map is drawn in with a pen, showing your place, the station, the way between them and the roads, rivers and parks around, with a scale bar and both prices. Set it up under **Settings → Fuel**: enter your free API key from [Tankerkönig](https://onboarding.tankerkoenig.de/) (register once, the key comes by e-mail), type your address, pick it from the suggestions and choose a radius and E5 or E10. Prices are the official ones of the Markttransparenzstelle für Kraftstoffe (MTS-K via Tankerkönig, CC BY 4.0), read every five minutes with one request for all fuels. Address suggestions come from Photon (OpenStreetMap). Maps are drawn from [OpenFreeMap](https://openfreemap.org) vector tiles (© OpenStreetMap contributors), also free and without a key; the app keeps the tiles it used in its data folder.
- **Time:** time tracking for your customers. The card on the left shows the chosen customer with its icon, today's time, the open (not yet billed) time and the last bill. Tap the big button in the middle to start; while it runs, a green ring fills once a minute around the stopwatch. Tap it again to stop; the recorded time floats up from the button. Tap the card to pick another customer; starting one stops the other. A green dot marks the running customer in the list and on the Time app in the launcher. The display only starts and stops: customers, billing and corrections live in the settings window.
- **Detail view:** tap a card to see every limit window, including per-model weekly limits and the tool's API value over 30 days.
- **Costs:** the **$** button at the bottom shows today, 7 and 30 days and a bar per day for the last two weeks.
- **Refresh:** the ⟳ button at the bottom right reads the usage again immediately.

### Time tracking

**Settings → Time** holds the time sheet:
- **Customers:** a name and one of 16 hand-drawn icons, the same ones the display shows. Each card shows the open time and today's time, with buttons to start or stop the timer and to bill.
- **Bill:** a confirm shows the time rounded up as set under **Billing** (exact, 6, 15 or 30 minutes), and the recorded time. **Bill now** takes the customer's open times off the list and keeps them in the bill; the open time starts from zero. The bill text (every time and the total) is copied to the clipboard for your invoice. **Undo** puts the times back; **Copy** copies a bill again.
- **Details** (the arrow on a card): the last 14 days as bars, the open times with their source (display, app or AI), deleting a time, adding a time afterwards (date, from, to, note; past midnight works), editing name, note and icon, archiving (hides the customer, keeps its bills) and deleting.
- The tray menu shows the running timer and a **Stop timer** item.

Everything lives in one file, `timesheet.json` (see [Files](#files)). The tray app, the settings window and the MCP server all write it under a lock, and the display follows changes within a second.

**AI access (MCP).** `rusty-buddy --mcp` is an MCP server over stdio. Claude Code, Codex and other MCP clients can then read and run the time tracking: `time_status`, `time_list_customers`, `time_create_customer`, `time_update_customer`, `time_delete_customer`, `time_start`, `time_stop`, `time_list_entries`, `time_add_entry`, `time_update_entry`, `time_delete_entry`, `time_bill`, `time_undo_bill` and `time_list_bills`. `rusty_buddy_status` returns what the display shows: usage limits, costs and fuel prices. Under **Settings → Time → AI access**, **Connect** adds the server to Claude Code (`claude mcp add --scope user`) or to Codex (`~/.codex/config.toml`); start a new session afterwards. Times are written like `2026-12-12 09:30`, `09:30` (today), `12.12.2026 09:30` or RFC 3339. Ask, for example, *"How much time is open for Studio Nord?"* or *"Record 90 minutes for Bäckerei Krume this morning, menu export."*

If taps land in the wrong place, turn on **Settings → Display → Touch debug**: the display shows a red dot where it senses your finger, with the coordinates, and the app writes every tap to its log.

### Linux notes

- **Runtime libraries** (only for the plain binary; the packages pull them in): `libgtk-3-0`, `libayatana-appindicator3-1` and `libudev1`. Most desktop distributions already have them.
- **GNOME:** the tray icon needs the *AppIndicator and KStatusNotifierItem Support* extension.
- **USB access:** if Linux blocks access to the serial port, the settings window opens by itself and shows **Allow access**. It installs a udev rule through polkit (one password prompt). The rule also tells ModemManager to leave the board alone. The alternative is to add yourself to the `dialout` group (`uucp` on Arch).

## Building

**App:**

```sh
cargo build --release          # target/release/rusty-buddy(.exe)
cargo run -- --probe           # print detected tools, their usage and serial ports
cargo run -- --settings        # open the settings window only (add --page display|tools|general for a tab)
cargo run -- --costs           # print the estimated API cost of the last 30 days
```

Linux build dependencies: `libgtk-3-dev libayatana-appindicator3-dev libudev-dev libxdo-dev`.

**Firmware.** Written in Rust (`firmware/display`): the whole user interface on LVGL 9, the serial protocol, power and link state and the live bridge. PlatformIO builds it for the ESP32-S3 and links it with a thin C++ layer (`firmware/src/main.cpp`: LovyanGFX for panel and touch, the USB serial port, settings in flash). It needs the Espressif Rust toolchain once:

```sh
pip install platformio
cargo install espup && espup install    # Rust for the ESP32-S3 (xtensa)
git submodule update --init firmware/lvgl
cd firmware && pio run         # writes firmware/dist/rusty-buddy-fw.bin (merged image, offset 0x0)
```

Without hardware, the simulator renders every screen into PPM screenshots: `firmware/display/tools/shots.sh` (Windows needs the Visual Studio C compiler for LVGL). `cargo test -p rb-ui` in `firmware/display` tests the protocol.

The app embeds `firmware/dist/rusty-buddy-fw.bin` when you build it. That image is committed to the repository, because GitHub only builds the desktop app: after changing the firmware, run `pio run` and commit the new image. You can flash from the command line with `rusty-buddy --flash COM5` (or `/dev/ttyACM0`), or during development with `pio run -t upload`.

**Releases:** on GitHub, open *Actions → Release → Run workflow* and pick **patch**, **minor** or **major**. The workflow:
- computes the next version from the latest `v*` tag (the first release is `0.0.1`) and commits it to `app/Cargo.toml`,
- builds the app with the committed firmware embedded: Windows `.exe` and `.msi` ([WiX](../packaging/windows)), Linux binary, `.deb` and `.rpm` for x86_64 and aarch64, and a `.flatpak` for x86_64 ([manifest](../packaging/flatpak)),
- creates the tag and the release together, marked as latest, with `.sha256` files for every download and the commits since the previous release as notes.

With the GitHub CLI: `gh workflow run release.yml -f bump=patch`.

While the repository is private, the updater needs `RUSTY_BUDDY_GITHUB_TOKEN` (a token with read access) in its environment. Once the repository is public it needs nothing.

## Files

| What | Windows | Linux | macOS |
|---|---|---|---|
| Settings | `%APPDATA%\rusty-buddy\config\config.toml` | `~/.config/rusty-buddy/config.toml` | `~/Library/Application Support/rusty-buddy/config.toml` |
| Time sheet | `%APPDATA%\rusty-buddy\config\timesheet.json` | `~/.config/rusty-buddy/timesheet.json` | `~/Library/Application Support/rusty-buddy/timesheet.json` |
| Logs, status, price list cache | `%LOCALAPPDATA%\rusty-buddy\data\` | `~/.local/share/rusty-buddy/` | `~/Library/Application Support/rusty-buddy/` |

Remove everything with `rusty-buddy --uninstall` (your settings file is kept).

## Serial protocol

Newline-delimited JSON at any baud rate on the ESP32-S3's native USB serial port (VID `303A`).

| Direction | Message | Meaning |
|---|---|---|
| PC → display | `{"t":"hello"}` | handshake; the display answers with `{"t":"hello","fw":"rusty-buddy","ver":…}` |
| PC → display | `{"t":"state","now":…,"tz":…,"providers":[{"id","name","plan","color","ok","err","upd","c30","win":[{"l","u","r"}]}],"cost":{"t","w","m","x":[…],"s":[{"n","c","v":[…],"m"}]}}` | usage snapshot; `cost` amounts are in cents, `v` holds the last 14 days |
| PC → display | `{"t":"ping","now":…,"tz":…}` | heartbeat, every 20 s |
| PC → display | `{"t":"power","on":false}` | backlight off/on |
| PC → display | `{"t":"fuel","set":true,"err":"","place":…,"pet":"E5","r":5,"upd":…,"s":[{"id","n","a","d","o","di","b"}],"h":{"di":[…],"b":[…]}}` | fuel prices: up to 10 stations (`d` in 100 m, prices in tenths of a cent, 0 = none), `h` holds the cheapest price per half hour for the last 24 hours |
| display → PC | `{"t":"map","id":…,"w":…,"h":…}` | the user opened a station; asks for its map at the size of the map area |
| PC → display | `{"t":"mirror","on":true}` | live bridge: send the screen for the next 10 s (renewed every 3 s; each renewal resends the whole screen) |
| display → PC | `{"t":"fb","W","H","x","y","w","h","d":"…"}` | a changed band of the screen; `d` is base64 of runs (count u8, RGB565 u16 little endian) |
| PC → display | `{"t":"tap","x":…,"y":…}` | a click on the live view, as a tap on the display |
| PC → display | `{"t":"map","id":…,"hx","hy","sx","sy","mpx","r":"…"}` or `{"t":"map","id":…,"err":…}` | the station map: your place and the station in pixels, metres per 100 px, and the lines (`r`: a kind digit per line, then 4 characters per point, lines separated by `.`) |
| PC → display | `{"t":"cfg","bri":170,"timeout":120,"rot":1,"lang":"de","left":true,"dbg":false,"theme":"claude"}` | display settings (`left`: gauges show what is left instead of what is used; `dbg`: touch debug overlay, not stored on the display; `theme`: `rusty`, `claude`, `codex`, `volt`, `synth` or `panda`, unknown names are ignored; `rot`, `lang` and `theme` restart the display) |
| PC → display | `{"t":"time","now":…,"tz":…,"c":[{"id","n","i","o","d","lb":[at,secs]}],"run":{"c","s"},"last":…}` | time tracking: up to 12 customers (`i` icon index into `time_icons.inc`, `o` open and `d` today's seconds without the running timer, `lb` the last bill), the running timer (`run`, or `null`) and the customer picked last |
| display → PC | `{"t":"time","do":"start","c":…}` or `{"t":"time","do":"stop"}` | the big button was tapped; the app records it and sends `time` back |
| display → PC | `{"t":"refresh"}` | the refresh button was tapped |
| display → PC | `{"t":"touch","x":…,"y":…,"rx":…,"ry":…}` | finger down (only in touch debug mode) |
