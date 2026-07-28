# blink-test-rs

A `no_std` Rust firmware project for the **Raspberry Pi Pico 2 W** (RP2350, Cortex-M33) built on [Embassy](https://embassy.dev/). It reads humidity from a DHT11 sensor and displays it as a bar graph on 8 LEDs driven by a 74HC595 shift register, while keeping the Pico's onboard LED lit to show the board is alive.

## What it does

- Brings up the CYW43 wireless chip (the onboard LED on the Pico 2 W is wired to the CYW43's GPIO0, not a regular Pico pin, so it can only be controlled by loading the chip's firmware and driving it over a PIO-emulated SPI bus) and turns the onboard LED on as a "running" indicator.
- Reads relative humidity from a DHT11 sensor connected via its single-wire protocol on GP19.
- Every 2 seconds, quantizes the humidity reading (0–100%) into a bar-graph mask — 1 LED per ~12.5% humidity, up to all 8 LEDs at 100% — and shifts it out to a 74HC595 shift register to light the corresponding LEDs.
- Logs each reading and the resulting LED mask over RTT via `defmt`.

## Hardware wiring

| Signal | Pico Pin | Purpose |
|---|---|---|
| 74HC595 SER (data) | GP16 | Bit-banged SPI MOSI |
| 74HC595 SRCLK (clock) | GP17 | Bit-banged SPI CLK |
| 74HC595 RCLK (latch) | GP18 | Latches shifted bits to outputs |
| 74HC595 ~OE | GP20 | Tied low on-board (always enabled); pin only satisfies the driver API |
| 74HC595 ~CLR | GP21 | Tied high on-board (never cleared); pin only satisfies the driver API |
| DHT11 data | GP19 | Single-wire temp/humidity protocol (open-drain) |
| Onboard LED | CYW43 GPIO0 | Driven via PIO0 + DMA, not a plain GPIO pin |

None of GP16/GP17/GP18 sit on a hardware SPI peripheral's MOSI+CLK pair, so the 74HC595 is driven with a small bit-banged `embedded-hal-async::SpiBus` implementation instead of real SPI hardware.

## Building

Requires the `thumbv8m.main-none-eabihf` Rust target (configured in `.cargo/config.toml`):

```sh
rustup target add thumbv8m.main-none-eabihf
cargo build --release
```

## Flashing

This project is set up for the [Raspberry Pi Pico VS Code extension](https://marketplace.visualstudio.com/items?itemName=raspberry-pi.raspberry-pi-pico), which provides the `Compile Project` and `Run Project` build tasks (`.vscode/tasks.json`) and drives flashing via `picotool`.

To flash manually, put the board in BOOTSEL mode and use `picotool`:

```sh
cargo build --release
picotool load -x target/thumbv8m.main-none-eabihf/release/blink-test-rs -t elf
```

Logs are emitted via `defmt-rtt` and can be viewed with `probe-rs` or any RTT-capable debug probe.

## Dependencies

Built on the [Embassy](https://embassy.dev/) async embedded framework: `embassy-rp`, `embassy-executor`, `embassy-time`, plus `cyw43`/`cyw43-pio` for the wireless chip's LED, `driver-74hc595` for the shift register, and `embedded-dht-rs` for the DHT11 sensor.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
