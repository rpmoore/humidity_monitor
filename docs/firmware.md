---
type: Firmware Module
title: Humidity Bar Graph Firmware
description: Embassy RP2350 firmware displaying DHT11 humidity as an LED bar graph on a 74HC595.
resource: https://github.com/rpmoore/humidity_monitor/blob/main/src/main.rs
tags: [firmware, embassy, rp2350, dht11, embedded]
---

# Overview

The firmware is a `no_std` async Rust program built on
[Embassy](https://embassy.dev/) for the Raspberry Pi Pico 2 W (RP2350). On
boot it:

1. Brings up the CYW43 wireless chip and turns its GPIO0 (the onboard LED) on
   as a "running" indicator. See [Hardware Wiring](hardware.md) for why the
   LED requires the wireless chip at all.
2. Initializes a bit-banged SPI bus for a 74HC595 shift register and an
   open-drain pin for a DHT11 sensor.
3. Loops forever: reads humidity from the DHT11, quantizes it into an 8-bit
   LED mask, shifts the mask out to the 74HC595, and sleeps for 2 seconds.

# Schema

## `humidity_to_led_mask(humidity_percent: u8) -> u8`

Quantizes a 0-100 humidity percentage into a bar-graph mask for the 8 shift
register outputs by rounding to the nearest 1/8th of 100% (~12.5% per LED):
the first LED lights at 7% humidity, and all 8 light at 100%.

## `init_shift_register(...) -> ShiftRegister<...>`

Constructs the 74HC595 driver over the bit-banged SPI bus, with the latch,
`~OE`, and `~CLR` pins wired per [Hardware Wiring](hardware.md).

## `init_dht11(data_pin) -> Dht11<...>`

Constructs the DHT11 driver on an `OutputOpenDrain` pin, since the sensor's
single-wire protocol needs to both drive low and float high via its own
pull-up.

## `init_led(...) -> cyw43::Control`

Powers on the CYW43 wireless chip, uploads its firmware and CLM blobs, spawns
its background driver task, and returns a handle for toggling its GPIO0.

# Examples

```rust
let mask = humidity_to_led_mask(62); // -> 0b0001_1111 (5 of 8 LEDs lit)
```
