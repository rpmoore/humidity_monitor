---
type: Build Process
title: Build & Flash
description: How to compile and flash the firmware onto a Raspberry Pi Pico 2 W.
resource: https://github.com/rpmoore/humidity_monitor/blob/main/.cargo/config.toml
tags: [build, cargo, picotool, ci]
---

# Steps

1. Install the target: `rustup target add thumbv8m.main-none-eabihf`.
2. Build: `cargo build --release`. The target and linker flags are pinned in
   `.cargo/config.toml`; `build.rs` generates `memory.x` from `rp2350.x` at
   build time.
3. Flash over `picotool` with the board in BOOTSEL mode:

   ```sh
   picotool load -x target/thumbv8m.main-none-eabihf/release/blink-test-rs -t elf
   ```

4. View logs over RTT (`defmt-rtt`) with `probe-rs` or any RTT-capable debug
   probe.

# Notes

The [Raspberry Pi Pico VS Code extension][pico-ext] provides equivalent
`Compile Project` and `Run Project` tasks in `.vscode/tasks.json` that wrap
the same `cargo`/`picotool` calls. See the [Firmware Overview](/firmware.md)
for what the resulting binary does at runtime.

[pico-ext]: https://marketplace.visualstudio.com/items?itemName=raspberry-pi.raspberry-pi-pico
