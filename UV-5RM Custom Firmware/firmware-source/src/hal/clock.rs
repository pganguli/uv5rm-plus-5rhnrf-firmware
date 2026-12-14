use at32f421_pac as pac;

#[cfg(not(feature = "ar5rm-nrf"))]
pub const SCLK_HZ: u32 = 120_000_000;
/// Stock 5RH NRF v0.14 runs at 104 MHz from the 16 MHz crystal (HEXT/2 x 13).
/// The HICK fallback (HICK/2 x 26) gives the same 104 MHz, so every
/// SCLK_HZ-derived timing constant stays valid on either path.
#[cfg(feature = "ar5rm-nrf")]
pub const SCLK_HZ: u32 = 104_000_000;

pub fn configure_system_clock(crm: &pac::Crm, flash: &pac::Flash) {
    if crm.cfg().read().sclksts().bits() != 0b00 {
        crm.cfg().modify(|_, w| unsafe { w.sclksel().bits(0b00) });
        while crm.cfg().read().sclksts().bits() != 0b00 {}
    }
    if crm.ctrl().read().pllen().bit_is_set() {
        crm.ctrl().modify(|_, w| w.pllen().clear_bit());
        while crm.ctrl().read().pllstbl().bit_is_set() {}
    }

    crm.ctrl().modify(|_, w| w.hicken().set_bit());
    while crm.ctrl().read().hickstbl().bit_is_clear() {}

    #[cfg(not(feature = "ar5rm-nrf"))]
    {
        crm.ctrl().modify(|_, w| w.hexten().set_bit());
        while crm.ctrl().read().hextstbl().bit_is_clear() {}
    }

    flash.psr().write(|w| unsafe { w.bits(0x153) });

    // PLLRCS=1 (HEXT) -> PLLHEXTDIV=1 (HEXT/2 = 8MHz PLL entry
    // reference) -> PLLMULT = 00_1101 ->
    // 8MHz * 15 = 120MHz
    #[cfg(not(feature = "ar5rm-nrf"))]
    crm.cfg().modify(|_, w| unsafe {
        w.pllrcs()
            .set_bit()
            .pllhextdiv()
            .set_bit()
            .pllmult3_0()
            .bits(0b1101)
            .pllmult5_4()
            .bits(0b00)
    });

    // Stock 5RH NRF v0.14 (SystemInit -> 0x0800B5C8): enable the 16 MHz
    // crystal, wait a bounded time for it, then PLL = HEXT/2 (8 MHz) x 13 =
    // 104 MHz with PLL_FREF = 2 (7.8125-8.33 MHz entry band, as the Artery
    // library routine at 0x080086D8 computes). If the crystal never settles,
    // fall back to HICK/2 (4 MHz) x 26 = 104 MHz with PLL_FREF = 0.
    #[cfg(feature = "ar5rm-nrf")]
    {
        crm.ctrl().modify(|_, w| w.hexten().set_bit());
        let mut hext_ok = false;
        for _ in 0..0x10000u32 {
            if crm.ctrl().read().hextstbl().bit_is_set() {
                hext_ok = true;
                break;
            }
        }
        if hext_ok {
            crm.cfg().modify(|_, w| unsafe {
                w.pllrcs().set_bit().pllhextdiv().set_bit().pllmult3_0().bits(0b1011).pllmult5_4().bits(0b00)
            });
            crm.pll().modify(|_, w| unsafe { w.pll_fref().bits(2) });
        } else {
            crm.ctrl().modify(|_, w| w.hexten().clear_bit());
            crm.cfg().modify(|_, w| unsafe {
                w.pllrcs().clear_bit().pllmult3_0().bits(0b1001).pllmult5_4().bits(0b01)
            });
        }
    }

    crm.ctrl().modify(|_, w| w.pllen().set_bit());
    while crm.ctrl().read().pllstbl().bit_is_clear() {}

    crm.cfg().modify(|_, w| unsafe { w.sclksel().bits(0b10) });
    while crm.cfg().read().sclksts().bits() != 0b10 {}
}
