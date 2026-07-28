//! SPDX-License-Identifier: MIT OR Apache-2.0
//!
//! Copyright (c) 2021–2024 The rp-rs Developers
//! Copyright (c) 2021 rp-rs organization
//! Copyright (c) 2025 Raspberry Pi Ltd.
//!
//! # GPIO 'Blinky' Example - Raspberry Pi Pico 2 W
//!
//! The onboard LED is wired to GPIO0 of the CYW43 wireless chip, reachable only over a
//! PIO-emulated SPI bus, so controlling it requires bringing up the wireless chip's
//! firmware and running its driver as a background async task via embassy-rp/cyw43.
//!
//! Also drives a 74hc595 serial-in/parallel-out shift register on GP16 (data/SER),
//! GP17 (clock/SRCLK), and GP18 (latch/RCLK). None of those three pins sit on a
//! hardware SPI peripheral's MOSI+CLK pair (GP16 is SPI0 MISO, GP17 is SPI0 CS), so
//! the SPI bus `driver-74hc595` expects is bit-banged over plain GPIO instead.
//! `~OE` and `~CLR` are hardwired on the board (tied to GND and VCC respectively), so
//! GP20/GP21 exist only to satisfy the driver's constructor and are never toggled.
//!
//! A DHT11 temperature/humidity sensor is read over its single-wire protocol on
//! GP19, and its humidity reading is quantized into a bar-graph mask driven out on
//! the shift register: 8 LEDs lit at 100% humidity, 1 LED at 10%, and so on.

#![no_std]
#![no_main]

use core::convert::Infallible;

use cyw43::aligned_bytes;
use cyw43_pio::{PioSpi, RM2_CLOCK_DIVIDER};
use defmt::*;
use defmt_rtt as _;
use driver_74hc595::ShiftRegister;
use embassy_executor::Spawner;
use embassy_rp::gpio::{Level, Output, OutputOpenDrain};
use embassy_rp::peripherals::{
    DMA_CH0, PIN_16, PIN_17, PIN_18, PIN_19, PIN_20, PIN_21, PIN_23, PIN_24, PIN_25, PIN_29, PIO0,
};
use embassy_rp::pio::{InterruptHandler, Pio};
use embassy_rp::{Peri, bind_interrupts, dma};
use embassy_time::{Duration, Timer};
use embedded_dht_rs::dht11::Dht11;
use embedded_hal::digital::OutputPin;
use embedded_hal::spi::ErrorType;
use embedded_hal_async::spi::SpiBus;
use panic_probe as _;
use static_cell::StaticCell;

/// Program metadata for `picotool info`
#[unsafe(link_section = ".bi_entries")]
#[used]
pub static PICOTOOL_ENTRIES: [embassy_rp::binary_info::EntryAddr; 4] = [
    embassy_rp::binary_info::rp_program_name!(c"Blinky Example"),
    embassy_rp::binary_info::rp_program_description!(
        c"Onboard LED, connected to GPIO 0 of the CYW43 wireless chip via PIO0 over SPI"
    ),
    embassy_rp::binary_info::rp_cargo_version!(),
    embassy_rp::binary_info::rp_program_build_attribute!(),
];

bind_interrupts!(struct Irqs {
    PIO0_IRQ_0 => InterruptHandler<PIO0>;
    DMA_IRQ_0 => dma::InterruptHandler<DMA_CH0>;
});

/// A minimal `embedded-hal-async` `SpiBus` that bit-bangs MOSI/CLK over plain GPIO
/// output pins, for driving SPI-shaped devices on pins that aren't wired to a
/// hardware SPI peripheral. Only `write` is meaningfully implemented, since the
/// 74hc595 has no MISO line to read back from.
struct BitBangSpi<MOSI, CLK> {
    mosi: MOSI,
    clk: CLK,
}

impl<MOSI, CLK> ErrorType for BitBangSpi<MOSI, CLK> {
    type Error = Infallible;
}

impl<MOSI, CLK> SpiBus for BitBangSpi<MOSI, CLK>
where
    MOSI: OutputPin<Error = Infallible>,
    CLK: OutputPin<Error = Infallible>,
{
    async fn read(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        words.fill(0);
        Ok(())
    }

    async fn write(&mut self, words: &[u8]) -> Result<(), Self::Error> {
        for &byte in words {
            for bit in (0..8).rev() {
                self.mosi.set_state((byte & (1 << bit) != 0).into())?;
                self.clk.set_high()?;
                self.clk.set_low()?;
            }
        }
        Ok(())
    }

    async fn transfer(&mut self, read: &mut [u8], write: &[u8]) -> Result<(), Self::Error> {
        self.write(write).await?;
        read.fill(0);
        Ok(())
    }

    async fn transfer_in_place(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        self.write(words).await
    }

    async fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// Bring up the 74hc595 shift register: `mosi_pin`/`clk_pin` are bit-banged as the SPI
/// bus, `latch_pin` drives RCLK, and `not_oe_pin`/`not_clr_pin` merely satisfy the
/// driver's constructor since `~OE`/`~CLR` are hardwired on the board.
fn init_shift_register(
    mosi_pin: Peri<'static, PIN_16>,
    clk_pin: Peri<'static, PIN_17>,
    latch_pin: Peri<'static, PIN_18>,
    not_oe_pin: Peri<'static, PIN_20>,
    not_clr_pin: Peri<'static, PIN_21>,
) -> ShiftRegister<
    BitBangSpi<Output<'static>, Output<'static>>,
    Output<'static>,
    Output<'static>,
    Output<'static>,
    embassy_time::Delay,
> {
    let spi = BitBangSpi {
        mosi: Output::new(mosi_pin, Level::Low),
        clk: Output::new(clk_pin, Level::Low),
    };
    let not_oe = Output::new(not_oe_pin, Level::Low);
    let not_clr = Output::new(not_clr_pin, Level::High);
    let latch = Output::new(latch_pin, Level::Low);

    ShiftRegister::new(spi, not_oe, not_clr, latch, embassy_time::Delay)
}

/// Bring up the DHT11 on GP19. The sensor's single-wire protocol needs the pin to
/// switch between driving low and floating high (via the sensor's own pull-up), which
/// is exactly `OutputOpenDrain`.
fn init_dht11(data_pin: Peri<'static, PIN_19>) -> Dht11<OutputOpenDrain<'static>, embassy_time::Delay> {
    let pin = OutputOpenDrain::new(data_pin, Level::High);
    Dht11::new(pin, embassy_time::Delay)
}

/// Quantizes a 0-100 humidity percentage into a bar-graph mask for the 8 shift
/// register outputs: 8 bits set at 100%, 1 bit set at 10%, none set below ~6%.
fn humidity_to_led_mask(humidity_percent: u8) -> u8 {
    let led_count = ((humidity_percent as u32 * 8 + 50) / 100).min(8) as u8;
    (1u16 << led_count).wrapping_sub(1) as u8
}

#[embassy_executor::task]
async fn cyw43_task(
    runner: cyw43::Runner<'static, cyw43::SpiBus<Output<'static>, PioSpi<'static, PIO0, 0>>>,
) -> ! {
    runner.run().await
}

/// Bring up the CYW43 wireless chip (power-on, firmware/CLM upload, PIO-SPI link) and
/// spawn its background driver task, returning a handle for controlling its GPIO0 - which
/// is where the onboard LED is actually wired.
///
/// Takes only the specific peripherals it needs (rather than the whole `Peripherals`
/// struct) so callers can freely use the rest of `Peripherals` for other things.
async fn init_led(
    spawner: Spawner,
    pwr_pin: Peri<'static, PIN_23>,
    cs_pin: Peri<'static, PIN_25>,
    pio0: Peri<'static, PIO0>,
    dio_pin: Peri<'static, PIN_24>,
    clk_pin: Peri<'static, PIN_29>,
    dma_ch0: Peri<'static, DMA_CH0>,
) -> cyw43::Control<'static> {
    let fw = aligned_bytes!("../cyw43-firmware/43439A0.bin");
    let clm = aligned_bytes!("../cyw43-firmware/43439A0_clm.bin");
    let nvram = aligned_bytes!("../cyw43-firmware/nvram_rp2040.bin");

    let pwr = Output::new(pwr_pin, Level::Low);
    let cs = Output::new(cs_pin, Level::High);
    let mut pio = Pio::new(pio0, Irqs);

    // RP2350 needs a slower PIO-SPI clock than the default; see
    // https://github.com/embassy-rs/embassy/issues/3960.
    let spi = PioSpi::new(
        &mut pio.common,
        pio.sm0,
        RM2_CLOCK_DIVIDER,
        pio.irq0,
        cs,
        dio_pin,
        clk_pin,
        dma::Channel::new(dma_ch0, Irqs),
    );

    static STATE: StaticCell<cyw43::State> = StaticCell::new();
    let state = STATE.init(cyw43::State::new());
    let (_net_device, mut control, runner) = cyw43::new(state, pwr, spi, fw, nvram).await;
    spawner.spawn(unwrap!(cyw43_task(runner)));

    control.init(clm).await;
    control
        .set_power_management(cyw43::PowerManagementMode::PowerSave)
        .await;

    control
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    info!("Program start");
    let p = embassy_rp::init(Default::default());

    let mut shift_register = init_shift_register(p.PIN_16, p.PIN_17, p.PIN_18, p.PIN_20, p.PIN_21);
    let mut dht11 = init_dht11(p.PIN_19);

    let mut control = init_led(
        spawner, p.PIN_23, p.PIN_25, p.PIO0, p.PIN_24, p.PIN_29, p.DMA_CH0,
    )
    .await;

    // turn on the on board led so we know it's on and running
    control.gpio_set(0, true).await;

    loop {
        match dht11.read() {
            Ok(reading) => {
                let mask = humidity_to_led_mask(reading.humidity);
                info!("humidity {}% -> led mask {:08b}", reading.humidity, mask);
                shift_register.load(&[mask]).await.unwrap();
                shift_register.latch().await.unwrap();
            }
            Err(_) => warn!("dht11 read failed"),
        }
        Timer::after(Duration::from_secs(2)).await;
    }
}
