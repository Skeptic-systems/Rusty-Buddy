# Rusty Buddy

A little desk display that shows how much of your AI coding limits you have used: Claude Code and Codex, with their 5-hour and weekly windows and reset countdowns. A small Rust tray app on your PC reads the numbers and sends them over USB to an ESP32-S3 touch display.

- **Hardware:** Freenove ESP32-S3 Display, 2.8" 240×320 IPS with capacitive touch (FNK0104B), connected over USB-C.
- **Desktop:** Windows, Linux and macOS (Apple silicon). Every release is built and tested on all three; macOS has had the least real-world use.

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

- **Detection.** The app looks for an installed Claude Code (`~/.claude/.credentials.json`, `$CLAUDE_CONFIG_DIR`, or `claude` on `PATH`) and Codex (`~/.codex/auth.json`, `$CODEX_HOME`, or `codex` on `PATH`). There is nothing to configure.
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

1. Download the package for your system from the [latest release](../../releases/latest) and install it (or run the plain binary).
2. Plug the display in. On first start the settings window opens with a three-step guide: plug in, install, find your AI tools. If the display still runs its factory firmware, click **Set up display**.
3. Close the window. The app keeps running in the tray. The tray menu shows your usage and costs at a glance; the display shows them in full.

The settings window holds settings only: **Display** (connection, brightness, orientation, power, touch debug), **AI tools** (which tools to track, how often), **Fuel** (your place, radius, petrol type and price key) and **General** (appearance, language, autostart, updates). `rusty-buddy --costs` prints the cost breakdown per model in a terminal.

On the display:
- **Looking for the app:** until the app answers, the buddy looks left and right for it. A brand-new display that finds no app after a few seconds shows where to get it, as a link and a QR code. **OK, done!** goes back to searching. When the app answers, the buddy cheers *Found you!* and the dashboard appears.
- **Home:** one card per tool. The ring shows the 5-hour window, the bar shows the weekly window, and the text below says when it resets. By default they show what is left of each limit; **Settings → Display → Gauges** switches them to what is used. Either way they turn green, yellow (from 60 % used) or red (from 85 % used) as the limit fills. The buddy shows how close you are to your limits: the light on its antenna is green when all is well, red and with a sweat drop near a limit, grey while it sleeps. It flashes when fresh data arrives, the buddy cheers when a limit resets and hops when you tap it.
- **Apps:** swipe up from the bottom edge to see all apps on the display: **Usage** and **Fuel**. The display always starts in Usage. Tap an app to open it; swipe down to go back to the one you came from.
- **Fuel:** fuel prices around your place (Germany only). Two tiles show the cheapest Super and Diesel price right now, each with a sketched curve of the last 24 hours; tap a tile to sort the stations by that fuel. The list shows each station's short name, distance and both prices, and the cheapest price is circled. The chart button at the bottom right opens the 24-hour trend with the time each price was lowest. Set it up under **Settings → Fuel**: type your address and pick it from the suggestions, choose a radius and E5 or E10, and paste a free [Tankerkönig key](https://onboarding.tankerkoenig.de). Prices come from the Markttransparenzstelle für Kraftstoffe via Tankerkönig (CC BY 4.0) and are read every five minutes, as Tankerkönig asks. Address suggestions come from Photon (OpenStreetMap).
- **Detail view:** tap a card to see every limit window, including per-model weekly limits and the tool's API value over 30 days.
- **Costs:** the **$** button at the bottom shows today, 7 and 30 days and a bar per day for the last two weeks.
- **Refresh:** the ⟳ button at the bottom right reads the usage again immediately.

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

**Firmware** (PlatformIO; Arduino core with LovyanGFX, LVGL 9 and ArduinoJson):

```sh
pip install platformio
cd firmware && pio run         # writes firmware/dist/rusty-buddy-fw.bin (merged image, offset 0x0)
```

The app embeds `firmware/dist/rusty-buddy-fw.bin` when you build it. That image is committed to the repository, because GitHub only builds the desktop app: after changing the firmware, run `pio run` and commit the new image. You can flash from the command line with `rusty-buddy --flash COM5` (or `/dev/ttyACM0`), or during development with `pio run -t upload`.

**Releases:** on GitHub, open *Actions → Release → Run workflow* and pick **patch**, **minor** or **major**. The workflow:
- computes the next version from the latest `v*` tag (the first release is `0.0.1`) and commits it to `app/Cargo.toml`,
- builds the app with the committed firmware embedded: Windows `.exe` and `.msi` ([WiX](packaging/windows)), Linux binary, `.deb` and `.rpm` for x86_64 and aarch64, and a `.flatpak` for x86_64 ([manifest](packaging/flatpak)),
- creates the tag and the release together, marked as latest, with `.sha256` files for every download and the commits since the previous release as notes.

With the GitHub CLI: `gh workflow run release.yml -f bump=patch`.

While the repository is private, the updater needs `RUSTY_BUDDY_GITHUB_TOKEN` (a token with read access) in its environment. Once the repository is public it needs nothing.

## Files

| What | Windows | Linux | macOS |
|---|---|---|---|
| Settings | `%APPDATA%\rusty-buddy\config\config.toml` | `~/.config/rusty-buddy/config.toml` | `~/Library/Application Support/rusty-buddy/config.toml` |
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
| PC → display | `{"t":"fuel","set":true,"err":"","place":…,"pet":"E5","r":5,"upd":…,"s":[{"n","a","d","o","di","b"}],"h":{"di":[…],"b":[…]}}` | fuel prices: up to 10 stations (`d` in 100 m, prices in tenths of a cent, 0 = none), `h` holds the cheapest price per half hour for the last 24 hours |
| PC → display | `{"t":"cfg","bri":170,"timeout":120,"rot":1,"lang":"de","left":true,"dbg":false}` | display settings (`left`: gauges show what is left instead of what is used; `dbg`: touch debug overlay, not stored on the display) |
| display → PC | `{"t":"refresh"}` | the refresh button was tapped |
| display → PC | `{"t":"touch","x":…,"y":…,"rx":…,"ry":…}` | finger down (only in touch debug mode) |
