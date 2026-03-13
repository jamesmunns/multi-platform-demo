#![no_std]

use embassy_mcxa::{gpio::{Input, Pull}, lpuart::{BbqConfig, BbqParts, BbqRxMode, LpuartBbq, LpuartBbqRx, LpuartBbqTx}};
use services::lpcomms::{ActiveComms, LowPowerDetect};

pub struct LpuartBbqPartsWrapper {
    pub config: BbqConfig,
    pub parts: BbqParts,
    pub mode: BbqRxMode,
}
pub struct LpuartBbqWrapper {
    pub uart: LpuartBbq,
    pub config: BbqConfig,
    pub mode: BbqRxMode,
}

impl LowPowerDetect for LpuartBbqPartsWrapper {
    type HiPowerMode = LpuartBbqWrapper;

    fn into_hi_power(self) -> Self::HiPowerMode {
        LpuartBbqWrapper {
            uart: LpuartBbq::new(self.parts, self.config, self.mode).unwrap(),
            config: self.config,
            mode: self.mode,
        }
    }

    async fn wait_for_knock(&mut self) {
        let mut input = Input::new(self.parts.rx_pin(), Pull::Up);
        input.wait_for_low().await;
    }
}

impl ActiveComms for LpuartBbqWrapper {
    type RxHalf = LpuartBbqRx;

    type TxHalf = LpuartBbqTx;

    type LowPowerMode = LpuartBbqPartsWrapper;

    fn split(&mut self) -> (&mut Self::RxHalf, &mut Self::TxHalf) {
        self.uart.split()
    }

    fn into_low_power(self) -> Self::LowPowerMode {
        let Self { uart, config, mode } = self;
        let parts = uart.teardown();
        LpuartBbqPartsWrapper {
            config,
            parts,
            mode,
        }
    }
}
