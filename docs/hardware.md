---
type: Hardware Wiring
title: Pico 2 W Wiring
description: GPIO pin mapping between the Pico 2 W, the 74HC595, and the DHT11.
resource: https://github.com/rpmoore/humidity_monitor/blob/main/src/main.rs
tags: [hardware, gpio, wiring]
---

# Schema

| Signal | Pico Pin | Purpose |
|---|---|---|
| 74HC595 SER (data) | GP16 | Bit-banged SPI MOSI |
| 74HC595 SRCLK (clock) | GP17 | Bit-banged SPI CLK |
| 74HC595 RCLK (latch) | GP18 | Latches shifted bits to outputs |
| 74HC595 ~OE | GP20 | Tied low on-board (always enabled); pin only satisfies the driver API |
| 74HC595 ~CLR | GP21 | Tied high on-board (never cleared); pin only satisfies the driver API |
| DHT11 data | GP19 | Single-wire temp/humidity protocol (open-drain) |
| Onboard LED | CYW43 GPIO0 | Driven via PIO0 + DMA, not a plain GPIO pin |

# Notes

None of GP16/GP17/GP18 sit on a hardware SPI peripheral's MOSI+CLK pair, so the
74HC595 is driven with a bit-banged `embedded-hal-async::SpiBus` implementation
instead of real SPI hardware.

The onboard LED is wired to GPIO0 of the CYW43 wireless chip rather than a
regular Pico pin, so it can only be controlled by loading the chip's firmware
and driving it over a PIO-emulated SPI bus. See the [Firmware Overview](/firmware.md)
for how that's brought up.
