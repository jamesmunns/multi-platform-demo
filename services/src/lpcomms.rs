//! Low Power Comms
//!
//! This is an example that uses a specialized UART for communications. At a high
//! level, it oscillates between two states:
//!
//! * Waiting for a "knock" packet in a low power state
//! * Processing incoming data in a high power state

use embassy_time::{Duration, WithTimeout};
use embedded_io_async::{Read, Write};

/// Mode that waits for a "knock" packet, which is a short 16-byte packet
/// containing all zeroes. This is used to wake from the low power state, and
/// is typically implemented by using a GPIO on the UART RX line to detect the
/// falling edge of a UART word.
///
/// Implementors of this trait should put the hardware in the lowest power state
/// possible to reduce total power consumption.
pub trait LowPowerDetect {
    /// The type that this low-power mode can be converted into to resume normal
    /// UART operations.
    type HiPowerMode: ActiveComms;

    /// Convert this type into the active mode UART.
    fn into_hi_power(self) -> Self::HiPowerMode;

    /// Wait for the "knock" packet to occur. It is not specified when during
    /// the knock packet that this function returns, there may be additional
    /// data still being received when this function returns.
    ///
    /// Implementors should return as quickly as possible, e.g. as soon as possible
    /// after detecting the first falling edge of the first start bit.
    async fn wait_for_knock(&mut self);
}

/// Mode that is capable of operating as a normal bidirectional UART
///
/// This mode may take significant power to keep operational.
pub trait ActiveComms {
    /// The type of the receiving half of the bidirectional UART.
    type RxHalf: Read;
    /// The type of the transmitting half of the bidirectional UART.
    type TxHalf: Write;
    /// The type that this UART can be converted into when low power usage is necessary.
    type LowPowerMode: LowPowerDetect;

    /// Split the `ActiveComms` type into receive and transmit halves
    fn split(&mut self) -> (&mut Self::RxHalf, &mut Self::TxHalf);

    /// Convert this type into the low power mode.
    fn into_low_power(self) -> Self::LowPowerMode;
}

/// A sleepy loopback service
///
/// This service starts in the "low power" mode, waiting to detect a "knock" packet. Once
/// detected, the service will move to "high power" mode, repeating any incoming data back
/// out via the UART, until `timeout` passes without receiving data. At that time, the
/// service will move back to low power mode, and repeat.
///
/// On cancellation, it is unspecified what mode the UART is in, however the UART will be
/// dropped, as this service takes ownership. This service is intended to run "forever".
pub async fn sleepy_loopback<L, H>(
    mut lpmode: L,
    timeout: Duration,
) -> Result<(), &'static str>
where
    L: LowPowerDetect<HiPowerMode = H>,
    H: ActiveComms<LowPowerMode = L>,
{
    loop {
        lpmode.wait_for_knock().await;

        let mut buf = [0u8; 16];
        let mut hipower = lpmode.into_hi_power();
        let (rx, tx) = hipower.split();

        // TODO: potentially discard any of "knock" packets by discarding any
        // frames with an invalid starting word or

        loop {
            let res = rx.read(&mut buf).with_timeout(timeout).await;
            let Ok(res) = res else {
                // timeout!
                break;
            };
            let Ok(got) = res else {
                // read error?
                continue;
            };
            let _ = tx.write_all(&buf[..got]).await;
        }

        lpmode = hipower.into_low_power();
    }
}
