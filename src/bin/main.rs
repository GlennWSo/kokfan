#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use core::sync::atomic::{AtomicBool, Ordering};

use embassy_futures::select::{Either, select};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use esp_hal::gpio::{Input, InputConfig, Pull};
use esp_hal::i2c;
use esp_hal::i2c::master::I2c;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::{clock::CpuClock, interrupt::software::SoftwareInterruptControl};

use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_println::println;
use s3_embassy::{Channel, DigitalOutputs};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    // generator version: 1.3.0
    // generator parameters: --chip esp32s3 -o esp32s3-wroom-1-octal-psram -o unstable-hal -o embassy

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    {
        // The following pins are used to bootstrap the chip. They are available
        // for use, but check the datasheet of the module for more information on them.
        // - GPIO0
        // - GPIO3
        // - GPIO45
        // - GPIO46
        // These GPIO pins are in use by some feature of the module and should not be used.
        let _ = peripherals.GPIO27;
        let _ = peripherals.GPIO28;
        let _ = peripherals.GPIO29;
        let _ = peripherals.GPIO30;
        let _ = peripherals.GPIO31;
        let _ = peripherals.GPIO32;
        let _ = peripherals.GPIO33;
        let _ = peripherals.GPIO34;
        let _ = peripherals.GPIO35;
        let _ = peripherals.GPIO36;
        let _ = peripherals.GPIO37;
    };
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_interrupt = SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    esp_rtos::start(timg0.timer0, sw_interrupt.software_interrupt0);

    let di_cfg = InputConfig::default().with_pull(Pull::Up);
    let input_1 = Input::new(peripherals.GPIO4, di_cfg); // DI1
    let input_2 = Input::new(peripherals.GPIO5, di_cfg); // DI2
    // let input_7 = Input::new(peripherals.GPIO10, di_cfg); // DI7
    // let input_8 = Input::new(peripherals.GPIO11, di_cfg); // DI8
    spawner.spawn(fan_signal().unwrap());
    spawner.spawn(watch_di(input_2, input_1).unwrap());

    let i2c = I2c::new(peripherals.I2C0, i2c::master::Config::default())
        .unwrap()
        .with_sda(peripherals.GPIO42)
        .with_scl(peripherals.GPIO41);

    let mut digital_out = DigitalOutputs::new(i2c).unwrap_or_else(|e| {
        println!("ops {e}");
        panic!()
    });
    digital_out.set(Channel::D1, true).unwrap(); // when high it blocks output current
    loop {
        let run_fan = FAN_CMD.wait().await;
        // pin1.set_level(run_fan.into());
        digital_out.set(Channel::D1, !run_fan).unwrap();
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v1.1.0/examples
}

static INPUT_MEM: AtomicBool = AtomicBool::new(false);
static INPUT_CHANGED: Signal<CriticalSectionRawMutex, ()> = Signal::new();
// static INPUT_CHANGED: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static FAN_CMD: Signal<CriticalSectionRawMutex, bool> = Signal::new();

#[embassy_executor::task]
async fn fan_signal() {
    let mut fan_on = false;
    FAN_CMD.signal(fan_on);
    let overtime = Duration::from_secs(1);
    let mut any_input;
    loop {
        any_input = INPUT_MEM.load(Ordering::Acquire);
        match (any_input, fan_on) {
            (true, _) => {
                println!("Logic: Input active -> Requesting Fan ON");
                fan_on = true;
                FAN_CMD.signal(fan_on);
                INPUT_CHANGED.wait().await;
            }
            (false, true) => {
                println!("Logic: No input, starting overtime timer");
                match select(INPUT_CHANGED.wait(), Timer::after(overtime)).await {
                    Either::First(_input_changed) => {}
                    Either::Second(_timer) => {
                        println!("Logic: Overtime is done, shutdown fan");
                        fan_on = false;
                        FAN_CMD.signal(fan_on);
                        INPUT_CHANGED.wait().await;
                    }
                }
            }
            (false, false) => {
                println!("Logic: No input, but fan is already of, doing nothing...");
                INPUT_CHANGED.wait().await;
            }
        };
    }
}

#[embassy_executor::task(pool_size = 1)]
async fn watch_di(mut on_signal: Input<'static>, mut off_signal: Input<'static>) {
    INPUT_CHANGED.signal(());
    let mut is_on = false;

    loop {
        if !is_on {
            on_signal.wait_for_falling_edge().await;
            Timer::after_millis(50).await;
            if on_signal.is_high() {
                continue;
            }
            println!("on switch triggered");
            is_on = true;
        } else {
            off_signal.wait_for_falling_edge().await;
            Timer::after_millis(50).await;
            if off_signal.is_high() {
                continue;
            }
            println!("off switch triggered");
            is_on = false;
        }
        INPUT_MEM.store(is_on, Ordering::Relaxed);
        INPUT_CHANGED.signal(());
    }
}
