//! Mooneye: cada ROM termina en `LD B,B` con números de Fibonacci si ha pasado.

use crate::common::{run_to_breakpoint, try_load_rom};

const LIMIT_SECONDS: u64 = 30;

fn run(rom: &str) -> Result<(), String> {
    let mut gb = try_load_rom(&format!("mooneye-test-suite/{rom}.gb"))?;
    let r = run_to_breakpoint(&mut gb, LIMIT_SECONDS)?;
    let result = [r.b, r.c, r.d, r.e, r.h, r.l];
    if result == [3, 5, 8, 13, 21, 34] {
        Ok(())
    } else {
        Err(format!("registros finales BCDEHL={result:02X?}"))
    }
}

macro_rules! passes {
    ($($name:ident => $rom:literal),+ $(,)?) => {
        $(#[test] fn $name() {
            if let Err(error) = run($rom) { panic!("{}: {error}", $rom); }
        })+
    };
}

passes! {
    timer_div_write => "acceptance/timer/div_write",
    timer_rapid_toggle => "acceptance/timer/rapid_toggle",
    timer_tim00 => "acceptance/timer/tim00",
    timer_tim00_div_trigger => "acceptance/timer/tim00_div_trigger",
    timer_tim01 => "acceptance/timer/tim01",
    timer_tim01_div_trigger => "acceptance/timer/tim01_div_trigger",
    timer_tim10 => "acceptance/timer/tim10",
    timer_tim10_div_trigger => "acceptance/timer/tim10_div_trigger",
    timer_tim11 => "acceptance/timer/tim11",
    timer_tim11_div_trigger => "acceptance/timer/tim11_div_trigger",
    timer_tima_reload => "acceptance/timer/tima_reload",
    timer_tima_write_reloading => "acceptance/timer/tima_write_reloading",
    timer_tma_write_reloading => "acceptance/timer/tma_write_reloading",

    bits_mem_oam => "acceptance/bits/mem_oam",
    bits_reg_f => "acceptance/bits/reg_f",
    bits_unused_hwio => "acceptance/bits/unused_hwio-GS",
    instr_daa => "acceptance/instr/daa",

    boot_div => "acceptance/boot_div-dmgABCmgb",
    boot_hwio => "acceptance/boot_hwio-dmgABCmgb",
    boot_regs => "acceptance/boot_regs-dmgABC",
    div_timing => "acceptance/div_timing",
    di_timing => "acceptance/di_timing-GS",
    ei_sequence => "acceptance/ei_sequence",
    ei_timing => "acceptance/ei_timing",
    halt_ime0_ei => "acceptance/halt_ime0_ei",
    halt_ime0_nointr_timing => "acceptance/halt_ime0_nointr_timing",
    halt_ime1_timing => "acceptance/halt_ime1_timing",
    halt_ime1_timing2 => "acceptance/halt_ime1_timing2-GS",
    if_ie_registers => "acceptance/if_ie_registers",
    interrupts_ie_push => "acceptance/interrupts/ie_push",
    intr_timing => "acceptance/intr_timing",
    rapid_di_ei => "acceptance/rapid_di_ei",
    reti_intr_timing => "acceptance/reti_intr_timing",
    pop_timing => "acceptance/pop_timing",
    serial_boot_sclk_align => "acceptance/serial/boot_sclk_align-dmgABCmgb",
    add_sp_e_timing => "acceptance/add_sp_e_timing",
    call_timing => "acceptance/call_timing",
    call_timing2 => "acceptance/call_timing2",
    call_cc_timing => "acceptance/call_cc_timing",
    call_cc_timing2 => "acceptance/call_cc_timing2",
    jp_timing => "acceptance/jp_timing",
    jp_cc_timing => "acceptance/jp_cc_timing",
    ld_hl_sp_e_timing => "acceptance/ld_hl_sp_e_timing",
    push_timing => "acceptance/push_timing",
    ret_timing => "acceptance/ret_timing",
    ret_cc_timing => "acceptance/ret_cc_timing",
    reti_timing => "acceptance/reti_timing",
    rst_timing => "acceptance/rst_timing",

    oam_dma_basic => "acceptance/oam_dma/basic",
    oam_dma_reg_read => "acceptance/oam_dma/reg_read",
    oam_dma_restart => "acceptance/oam_dma_restart",
    oam_dma_sources => "acceptance/oam_dma/sources-GS",
    oam_dma_start => "acceptance/oam_dma_start",
    oam_dma_timing => "acceptance/oam_dma_timing",

    ppu_hblank_ly_scx_timing => "acceptance/ppu/hblank_ly_scx_timing-GS",
    ppu_intr_1_2_timing => "acceptance/ppu/intr_1_2_timing-GS",
    ppu_intr_2_0_timing => "acceptance/ppu/intr_2_0_timing",
    ppu_intr_2_mode0_timing => "acceptance/ppu/intr_2_mode0_timing",
    ppu_intr_2_mode0_timing_sprites => "acceptance/ppu/intr_2_mode0_timing_sprites",
    ppu_intr_2_mode3_timing => "acceptance/ppu/intr_2_mode3_timing",
    ppu_intr_2_oam_ok_timing => "acceptance/ppu/intr_2_oam_ok_timing",
    ppu_lcdon_timing => "acceptance/ppu/lcdon_timing-GS",
    ppu_lcdon_write_timing => "acceptance/ppu/lcdon_write_timing-GS",
    ppu_stat_irq_blocking => "acceptance/ppu/stat_irq_blocking",
    ppu_stat_lyc_onoff => "acceptance/ppu/stat_lyc_onoff",
    ppu_vblank_stat_intr => "acceptance/ppu/vblank_stat_intr-GS",

    mbc1_bits_bank1 => "emulator-only/mbc1/bits_bank1",
    mbc1_bits_bank2 => "emulator-only/mbc1/bits_bank2",
    mbc1_bits_mode => "emulator-only/mbc1/bits_mode",
    mbc1_bits_ramg => "emulator-only/mbc1/bits_ramg",
    mbc1_multicart_rom_8mb => "emulator-only/mbc1/multicart_rom_8Mb",
    mbc1_ram_64kb => "emulator-only/mbc1/ram_64kb",
    mbc1_ram_256kb => "emulator-only/mbc1/ram_256kb",
    mbc1_rom_512kb => "emulator-only/mbc1/rom_512kb",
    mbc1_rom_1mb => "emulator-only/mbc1/rom_1Mb",
    mbc1_rom_2mb => "emulator-only/mbc1/rom_2Mb",
    mbc1_rom_4mb => "emulator-only/mbc1/rom_4Mb",
    mbc1_rom_8mb => "emulator-only/mbc1/rom_8Mb",
    mbc1_rom_16mb => "emulator-only/mbc1/rom_16Mb",

    mbc2_bits_ramg => "emulator-only/mbc2/bits_ramg",
    mbc2_bits_romb => "emulator-only/mbc2/bits_romb",
    mbc2_bits_unused => "emulator-only/mbc2/bits_unused",
    mbc2_ram => "emulator-only/mbc2/ram",
    mbc2_rom_512kb => "emulator-only/mbc2/rom_512kb",
    mbc2_rom_1mb => "emulator-only/mbc2/rom_1Mb",
    mbc2_rom_2mb => "emulator-only/mbc2/rom_2Mb",

    mbc5_rom_512kb => "emulator-only/mbc5/rom_512kb",
    mbc5_rom_1mb => "emulator-only/mbc5/rom_1Mb",
    mbc5_rom_2mb => "emulator-only/mbc5/rom_2Mb",
    mbc5_rom_4mb => "emulator-only/mbc5/rom_4Mb",
    mbc5_rom_8mb => "emulator-only/mbc5/rom_8Mb",
    mbc5_rom_16mb => "emulator-only/mbc5/rom_16Mb",
    mbc5_rom_32mb => "emulator-only/mbc5/rom_32Mb",
    mbc5_rom_64mb => "emulator-only/mbc5/rom_64Mb",
}
