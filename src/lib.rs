#![no_std]

use esp_hal::{
    Blocking,
    gpio::Input,
    i2c::{self, master::I2c},
};

/// Helper wrapper for the 8 Digital Outputs on the TCA9554PWR I2C expander
pub struct DigitalOutputs<'d> {
    i2c: I2c<'d, Blocking>,
    state: u8,
}

#[repr(u8)]
pub enum Channel {
    D1,
    D2,
    D3,
    D4,
    D5,
    D6,
    D7,
    D8,
}

impl<'d> DigitalOutputs<'d> {
    const TCA9554_ADDR: u8 = 0x20;
    const REG_OUTPUT: u8 = 0x01;
    const REG_CONFIG: u8 = 0x03;

    pub fn new(mut i2c: I2c<'d, Blocking>) -> Result<Self, i2c::master::Error> {
        // Set all 8 pins (P0..P7 = DO1..DO8) as outputs (0 = output, 1 = input)
        i2c.write(Self::TCA9554_ADDR, &[Self::REG_CONFIG, 0x00])?;
        // Start with all outputs OFF
        i2c.write(Self::TCA9554_ADDR, &[Self::REG_OUTPUT, 0x00])?;
        Ok(Self {
            i2c,
            state: 0b1111_1111,
        })
    }

    /// Set a single output channel (1..=8) ON (`true`) or OFF (`false`)
    pub fn set(&mut self, channel: Channel, on: bool) -> Result<(), i2c::master::Error> {
        let channel = channel as u8;
        let bit = 1 << (channel);
        if on {
            self.state |= bit;
        } else {
            self.state &= !bit;
        }
        self.i2c
            .write(Self::TCA9554_ADDR, &[Self::REG_OUTPUT, self.state])
    }

    /// Set all 8 outputs at once using a bitmask (bit 0 = DO1, bit 7 = DO8)
    pub fn write_mask(&mut self, mask: u8) -> Result<(), i2c::master::Error> {
        self.state = mask;
        self.i2c
            .write(Self::TCA9554_ADDR, &[Self::REG_OUTPUT, self.state])
    }
}
