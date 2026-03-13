#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_mcxa::clocks::PoweredClock;
use embassy_mcxa::clocks::config::{
    CoreSleep, Div8, FircConfig, FircFreqSel, FlashSleep, MainClockConfig, MainClockSource,
    VddDriveStrength, VddLevel,
};
use embassy_mcxa::clocks::periph_helpers::LpuartClockSel;
use embassy_mcxa::dma::DmaChannel;
use embassy_mcxa::lpuart::{BbqConfig, BbqParts, BbqRxMode};
use embassy_mcxa::{bind_interrupts, lpuart};
use embassy_time::Duration;
use mpd_mcxa2xx::LpuartBbqPartsWrapper;
use static_cell::ConstStaticCell;
use {defmt_rtt as _, embassy_mcxa as hal, panic_probe as _};

bind_interrupts!(struct Irqs {
    LPUART3 => lpuart::BbqInterruptHandler::<hal::peripherals::LPUART3>;
});

const SIZE: usize = 4096;
static RX_BUF: ConstStaticCell<[u8; SIZE]> = ConstStaticCell::new([0u8; SIZE]);
static TX_BUF: ConstStaticCell<[u8; SIZE]> = ConstStaticCell::new([0u8; SIZE]);

#[cfg_attr(
    feature = "executor-platform",
    embassy_executor::main(
        executor = "embassy_mcxa::executor::Executor",
        entry = "cortex_m_rt::entry"
    )
)]
#[cfg_attr(not(feature = "executor-platform"), embassy_executor::main)]
async fn main(spawner: Spawner) {
    let mut cfg = hal::config::Config::default();

    // Enable 180MHz clock source
    let mut fcfg = FircConfig::default();
    fcfg.frequency = FircFreqSel::Mhz180;
    fcfg.power = PoweredClock::NormalEnabledDeepSleepDisabled;
    fcfg.fro_hf_enabled = true;
    fcfg.clk_hf_fundamental_enabled = false;
    fcfg.fro_hf_div = Some(Div8::no_div());
    cfg.clock_cfg.firc = Some(fcfg);

    // Enable 12M osc
    cfg.clock_cfg.sirc.fro_12m_enabled = true;
    cfg.clock_cfg.sirc.fro_lf_div = Some(Div8::no_div());
    cfg.clock_cfg.sirc.power = PoweredClock::AlwaysEnabled;

    // Disable 16K osc
    cfg.clock_cfg.fro16k = None;

    // Disable external osc
    cfg.clock_cfg.sosc = None;

    // Disable PLL
    cfg.clock_cfg.spll = None;

    // Feed core from 180M osc
    cfg.clock_cfg.main_clock = MainClockConfig {
        source: MainClockSource::FircHfRoot,
        power: PoweredClock::NormalEnabledDeepSleepDisabled,
        ahb_clk_div: Div8::no_div(),
    };

    // Active mode: High power, Deep Sleep: Low power
    cfg.clock_cfg.vdd_power.active_mode.level = VddLevel::OverDriveMode;
    cfg.clock_cfg.vdd_power.active_mode.drive = VddDriveStrength::Normal;
    cfg.clock_cfg.vdd_power.low_power_mode.level = VddLevel::MidDriveMode;
    cfg.clock_cfg.vdd_power.low_power_mode.drive = VddDriveStrength::Low {
        enable_bandgap: false,
    };

    // Set to deep sleep for measuring power. Set to WfeUngated to see defmt logs
    cfg.clock_cfg.vdd_power.core_sleep = CoreSleep::DeepSleep;

    // Set flash doze, allowing internal flash clocks to be gated on sleep
    cfg.clock_cfg.vdd_power.flash_sleep = FlashSleep::FlashDoze;

    let p = hal::init(cfg);

    defmt::info!("LPUART DMA example starting...");

    // Create UART configuration
    let mut config = BbqConfig::default();
    config.baudrate_bps = 4_000_000;
    config.power = PoweredClock::NormalEnabledDeepSleepDisabled;
    config.source = LpuartClockSel::FroHfDiv;

    let rx_buf = RX_BUF.take();
    let tx_buf = TX_BUF.take();

    // Create UART instance with DMA channels
    let tx_dma = DmaChannel::new(p.DMA_CH0);
    let rx_dma = DmaChannel::new(p.DMA_CH1);
    let parts = BbqParts::new(
        p.LPUART3, Irqs, p.P4_5, tx_buf, tx_dma, p.P4_2, rx_buf, rx_dma,
    )
    .unwrap();
    let wrap = LpuartBbqPartsWrapper {
        config,
        parts,
        mode: BbqRxMode::MaxFrame { size: 1024 },
    };
    spawner.spawn(sleepy_loopy_task(wrap).unwrap());
}

#[embassy_executor::task]
async fn sleepy_loopy_task(parts: LpuartBbqPartsWrapper) {
    services::lpcomms::sleepy_loopback(parts, Duration::from_millis(100))
        .await
        .unwrap();
}
