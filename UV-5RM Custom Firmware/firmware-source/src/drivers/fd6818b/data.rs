//! DTMF, FSK and MDC1200 data modes.

use super::*;

#[allow(dead_code)]
impl<'a> Fd6818<'a> {
    /// Enters DTMF work mode. `tx = true` also sets the fixed encode gain,
    /// for dialing digits with `set_dtmf_digit`; `tx = false` is for
    /// decode-only (RX) use with `dtmf_digit_ready`/`read_dtmf_digit`.
    pub fn enter_dtmf_mode(&mut self, syst: &mut SYST, tx: bool) {
        self.write_reg(
            syst,
            REG_DTMF_ENABLE,
            DTMF_ENABLE_BASE | (DTMF_THRESHOLD << 7),
        );
        if tx {
            self.write_reg(syst, REG_TONE_GAIN, DTMF_TX_GAIN);
        }
        self.write_reg(syst, REG_WORK_MODE, WORK_MODE_DTMF);
    }

    pub fn exit_dtmf_mode(&mut self, syst: &mut SYST) {
        let temp = self.read_reg(syst, REG_DTMF_ENABLE) & 0xFFDF;
        self.write_reg(syst, REG_DTMF_ENABLE, temp);
        self.write_reg(syst, REG_TONE_GAIN, 0x0000);
    }

    /// Drives (or silences, with `None`) the DTMF dual-tone oscillator for
    /// one keypad digit
    pub fn set_dtmf_digit(&mut self, syst: &mut SYST, digit: Option<u8>) {
        let (tone1, tone2) = match digit {
            Some(d) => DTMF_KEYPAD[(d & 0x0F) as usize],
            None => (0, 0),
        };
        let word1 = if tone1 == 0 {
            0
        } else {
            Self::tone_reg_word(tone1 as u32)
        };
        let word2 = if tone2 == 0 {
            0
        } else {
            Self::tone_reg_word(tone2 as u32)
        };
        self.write_reg(syst, REG_TONE_FREQ, word1);
        self.write_reg(syst, REG_FSK_BAUD, word2);
    }

    /// True once a new decoded DTMF digit is ready (RX use)
    pub fn dtmf_digit_ready(&mut self, syst: &mut SYST) -> bool {
        if self.read_reg(syst, REG_WORK_MODE) & WORK_MODE_DTMF == 0 {
            return false;
        }
        if self.read_reg(syst, REG_STATUS) & 0x0001 != 0 {
            self.write_reg(syst, REG_INT_CLEAR, 0x0000);
            true
        } else {
            false
        }
    }

    /// Last decoded DTMF digit nibble, in `DTMF_KEYPAD` order.
    pub fn read_dtmf_digit(&mut self, syst: &mut SYST) -> u8 {
        ((self.read_reg(syst, REG_DTMF_RESULT) >> 8) & 0x0F) as u8
    }

    /// Enables the raw FSK modem for byte-oriented framed TX/RX (the
    /// generic substrate; not a protocol encoder by itself)
    #[allow(dead_code)]
    pub fn enter_fsk_mode(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_FSK_PREAMBLE, 0x00C1);
        self.write_reg(syst, REG_TONE_GAIN, 0x00E0);
        self.write_reg(syst, REG_FSK_BAUD, FSK_BAUD_1200);
        self.write_reg(syst, REG_FSK_5C, FSK_5C_VALUE);
        self.write_reg(syst, REG_FSK_5D, FSK_5D_VALUE);
        self.write_reg(
            syst,
            REG_FSK_CONTROL,
            FSK_CONTROL_BASE | FSK_CONTROL_RX_FIFO_CLEAR,
        );
        self.write_reg(
            syst,
            REG_FSK_CONTROL,
            FSK_CONTROL_BASE | FSK_CONTROL_RX_EN,
        );
        self.write_reg(syst, REG_WORK_MODE, WORK_MODE_FSK_RX);
    }

    #[allow(dead_code)]
    pub fn exit_fsk_mode(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_TONE_GAIN, 0x0000);
        self.write_reg(syst, REG_FSK_PREAMBLE, 0x0000);
    }

    /// Transmits one raw `FSK_FRAME_LEN`-word (16-byte) frame through the
    /// modem's FIFO and blocks until the chip reports it sent (or ~1s
    /// elapses without an ack)
    #[allow(dead_code)]
    pub fn fsk_transmit(
        &mut self,
        syst: &mut SYST,
        data: &[u16; FSK_FRAME_LEN],
    ) {
        self.write_reg(syst, REG_WORK_MODE, WORK_MODE_FSK_TX_IRQ);
        self.write_reg(
            syst,
            REG_FSK_CONTROL,
            FSK_CONTROL_BASE | FSK_CONTROL_TX_FIFO_CLEAR,
        );
        self.write_reg(syst, REG_FSK_CONTROL, FSK_CONTROL_BASE);
        for &word in data.iter() {
            self.write_reg(syst, REG_FSK_FIFO, word);
        }
        self.write_reg(
            syst,
            REG_FSK_CONTROL,
            FSK_CONTROL_BASE | FSK_CONTROL_TX_EN,
        );
        for _ in 0..200 {
            delay::ms(syst, 5);
            if self.read_reg(syst, REG_STATUS) & 0x0001 != 0 {
                break;
            }
        }
        self.write_reg(syst, REG_INT_CLEAR, 0x0000);
        self.write_reg(syst, REG_WORK_MODE, 0x0000);
        self.write_reg(syst, REG_FSK_CONTROL, FSK_CONTROL_BASE);
    }

    /// True once a full raw FSK frame is ready to read.
    #[allow(dead_code)]
    pub fn fsk_rx_ready(&mut self, syst: &mut SYST) -> bool {
        self.read_reg(syst, REG_WORK_MODE) & WORK_MODE_FSK_RX != 0
            && self.read_reg(syst, REG_STATUS) & 0x0001 != 0
    }

    #[allow(dead_code)]
    pub fn fsk_receive(&mut self, syst: &mut SYST) -> [u16; FSK_FRAME_LEN] {
        let mut data = [0u16; FSK_FRAME_LEN];
        for slot in data.iter_mut() {
            *slot = self.read_reg(syst, REG_FSK_FIFO);
        }
        self.write_reg(syst, REG_INT_CLEAR, 0x0000);
        data
    }

    pub fn enter_mdc1200_mode(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_FSK_PREAMBLE, MDC_PREAMBLE);
        self.write_reg(syst, REG_FSK_BAUD, FSK_BAUD_1200);
        self.write_reg(syst, REG_TONE_GAIN, MDC_GAIN);
        self.write_reg(syst, REG_FSK_5D, MDC_FRAME_LEN_FIELD);
        self.write_reg(
            syst,
            REG_FSK_CONTROL,
            FSK_CONTROL_BASE | FSK_CONTROL_RX_FIFO_CLEAR,
        );
        self.write_reg(
            syst,
            REG_FSK_CONTROL,
            FSK_CONTROL_BASE | FSK_CONTROL_RX_EN,
        );
        self.write_reg(syst, REG_WORK_MODE, WORK_MODE_MDC_ARM);
    }

    pub fn exit_mdc1200_mode(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_TONE_GAIN, 0x0000);
        self.write_reg(syst, REG_FSK_PREAMBLE, 0x0000);
    }

    /// Sends the fixed MDC1200 end-of-transmission burst and blocks until
    /// the chip reports it sent (or ~1s elapses without an ack).
    pub fn mdc1200_tone_tx(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_WORK_MODE, WORK_MODE_FSK_TX_IRQ);
        self.write_reg(
            syst,
            REG_FSK_CONTROL,
            FSK_CONTROL_BASE | FSK_CONTROL_TX_FIFO_CLEAR,
        );
        self.write_reg(syst, REG_FSK_CONTROL, FSK_CONTROL_BASE);

        let sync_hi = (MDC_SYNC[0] as u16) << 8 | MDC_SYNC[1] as u16;
        let sync_mid = (MDC_SYNC[2] as u16) << 8 | MDC_SYNC[3] as u16;
        let sync_lo = (MDC_SYNC[4] as u16) << 8 | 0x30;
        self.write_reg(syst, REG_MDC_SYNC_HI, sync_hi);
        self.write_reg(syst, REG_MDC_SYNC_MID, sync_mid);
        self.write_reg(syst, REG_FSK_5C, sync_lo);

        for &word in MDC_TXDATA.iter() {
            self.write_reg(syst, REG_FSK_FIFO, word);
        }
        delay::ms(syst, 20);

        self.write_reg(
            syst,
            REG_FSK_CONTROL,
            FSK_CONTROL_BASE | FSK_CONTROL_TX_EN,
        );
        for _ in 0..200 {
            delay::ms(syst, 5);
            if self.read_reg(syst, REG_STATUS) & 0x0001 != 0 {
                break;
            }
        }
        self.write_reg(syst, REG_INT_CLEAR, 0x0000);
        self.write_reg(syst, REG_WORK_MODE, 0x0000);
        self.write_reg(syst, REG_FSK_CONTROL, FSK_CONTROL_BASE);
    }
}
