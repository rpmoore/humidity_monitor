# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

`no_std`/`no_main` embedded Rust firmware for a Raspberry Pi Pico 2 W (RP2350,
Cortex-M33), built on the [Embassy](https://embassy.dev/) async executor. It
reads a DHT11 humidity sensor over a single-wire GPIO protocol and displays
the reading as an 8-LED bar graph on a 74HC595 shift register, while keeping
the Pico's onboard LED lit as a "running" indicator. See `README.md` and
`docs/` (an OKF documentation bundle — `docs/firmware.md`, `docs/hardware.md`,
`docs/build.md`) for the full behavioral and wiring writeup.

## Commands

Requires the `thumbv8m.main-none-eabihf` target (one-time setup):

```sh
rustup target add thumbv8m.main-none-eabihf
```

Build (target/linker flags come from `.cargo/config.toml`; `build.rs`
generates `memory.x` from `rp2350.x` at build time):

```sh
cargo build            # debug
cargo build --release
```

Flash (board must be in BOOTSEL mode):

```sh
picotool load -x target/thumbv8m.main-none-eabihf/release/blink-test-rs -t elf
```

Logs are emitted via `defmt-rtt`; view them with `probe-rs` or another
RTT-capable debug probe. `.vscode/tasks.json` provides equivalent `Compile
Project` / `Run Project` tasks via the Raspberry Pi Pico VS Code extension,
and `.vscode/launch.json` provides a `probe-rs` debug launch config.

There is no unit test suite — this is `no_std` firmware with no host-runnable
tests.

### Documentation lint (OKF)

`docs/` is an [OKF](https://github.com/GoogleCloudPlatform/knowledge-catalog/blob/main/okf/SPEC.md)
bundle, linted by [okf-lint](https://github.com/rpmoore/okf-lint) (max line
length 100). CI runs it on any push/PR touching `docs/**`
(`.github/workflows/okf-lint.yml`). To run/fix locally:

```sh
docker run --rm -v "$PWD/docs":/data:ro rpmoore/okf-lint /data              # lint
docker run --rm -v "$PWD/docs":/data --user "$(id -u):$(id -g)" rpmoore/okf-lint fmt /data  # autofix
```

CI pins the image to a specific digest (see `.github/workflows/okf-lint.yml`)
for reproducibility; bump that digest when picking up a new `okf-lint`
release (currently v0.2.0, needed for the `okf_version: "0.2"` bundle).

**When researching this codebase, read the `docs/` OKF bundle first** —
`docs/index.md` for the map, then `docs/firmware.md`, `docs/hardware.md`,
`docs/build.md` — before diving into `src/main.rs`. It's the curated summary
of behavior and wiring; use it to orient, then verify against the code.

**Whenever a change touches firmware behavior, pin wiring, or the
build/flash process, update the corresponding `docs/*.md` file(s) in the same
change**, and add an entry to `docs/log.md`. Run the `okf-lint` command above
against `docs/` before considering the change done — CI will fail the PR
otherwise.

## Architecture

Everything lives in `src/main.rs`. The `#[embassy_executor::main]` entry
point wires together three independent peripherals, each brought up by its
own `init_*` function so the rest of `Peripherals` stays free for the others:

- **`init_led`** — the onboard LED is *not* a plain RP2350 GPIO; it's wired to
  GPIO0 of the CYW43 wireless chip, reachable only over a PIO-emulated SPI
  bus. Bringing it up means loading the CYW43 firmware/CLM/nvram blobs
  (embedded from `cyw43-firmware/*.bin` via `aligned_bytes!`), spawning the
  `cyw43_task` background driver as an Embassy task, and returning a
  `cyw43::Control` handle used to toggle the LED.
- **`init_shift_register`** — drives a 74HC595 (SER/SRCLK/RCLK on
  GP16/17/18) via the `driver-74hc595` crate. None of those three pins sit on
  a hardware SPI peripheral's MOSI+CLK pair, so `BitBangSpi` (a minimal
  `embedded-hal-async::SpiBus` impl in this file) bit-bangs SPI writes over
  plain GPIO outputs instead. `~OE`/`~CLR` (GP20/21) are hardwired on the
  board and only exist to satisfy the driver's constructor.
- **`init_dht11`** — reads the DHT11 on GP19 via `embedded-dht-rs`, using an
  `OutputOpenDrain` pin since the sensor's single-wire protocol needs to both
  drive low and float high through its own pull-up.

The main loop (2s period) reads the DHT11, quantizes humidity into a bar-graph
mask via `humidity_to_led_mask` (0–100% → 0–8 lit LEDs), and shifts it out
through the 74HC595 (`load` + `latch`).

Build-time plumbing: `.cargo/config.toml` pins the target and linker flags
(`--nmagic`, `-Tlink.x`, `-Tdefmt.x`, `target-cpu=cortex-m33`) and sets
`DEFMT_LOG=debug`; `build.rs` copies `rp2350.x` into `OUT_DIR/memory.x` for
`cortex-m-rt`'s linker script to pick up.
