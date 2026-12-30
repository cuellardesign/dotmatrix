//! ROMs de Blargg: escriben su resultado por el puerto serie.

use crate::common::{CLOCK_HZ, load_rom};

const LIMIT_SECONDS: u64 = 60;

fn check(rom: &str) {
    let mut gb = load_rom(&format!("blargg/{rom}"));
    while gb.cycles() < LIMIT_SECONDS * CLOCK_HZ {
        for _ in 0..10_000 {
            gb.step();
        }
        let text = String::from_utf8_lossy(gb.serial_output());
        if text.contains("Passed") {
            return;
        }
        assert!(!text.contains("Failed"), "{rom}:\n{text}");
    }
    let text = String::from_utf8_lossy(gb.serial_output());
    panic!("{rom}: sin resultado tras {LIMIT_SECONDS} s emulados. Salida:\n{text}");
}

macro_rules! blargg {
    ($($name:ident => $rom:literal),+ $(,)?) => {
        $(#[test] fn $name() { check($rom); })+
    };
}

blargg! {
    cpu_instrs_01_special => "cpu_instrs/individual/01-special.gb",
    cpu_instrs_02_interrupts => "cpu_instrs/individual/02-interrupts.gb",
    cpu_instrs_03_op_sp_hl => "cpu_instrs/individual/03-op sp,hl.gb",
    cpu_instrs_04_op_r_imm => "cpu_instrs/individual/04-op r,imm.gb",
    cpu_instrs_05_op_rp => "cpu_instrs/individual/05-op rp.gb",
    cpu_instrs_06_ld_r_r => "cpu_instrs/individual/06-ld r,r.gb",
    cpu_instrs_07_jumps => "cpu_instrs/individual/07-jr,jp,call,ret,rst.gb",
    cpu_instrs_08_misc => "cpu_instrs/individual/08-misc instrs.gb",
    cpu_instrs_09_op_r_r => "cpu_instrs/individual/09-op r,r.gb",
    cpu_instrs_10_bit_ops => "cpu_instrs/individual/10-bit ops.gb",
    cpu_instrs_11_op_a_hl => "cpu_instrs/individual/11-op a,(hl).gb",
    cpu_instrs_all_in_one => "cpu_instrs/cpu_instrs.gb",
    instr_timing => "instr_timing/instr_timing.gb",
    mem_timing_01_read => "mem_timing/individual/01-read_timing.gb",
    mem_timing_02_write => "mem_timing/individual/02-write_timing.gb",
    mem_timing_03_modify => "mem_timing/individual/03-modify_timing.gb",
}

/// Las de sonido no usan el puerto serie: dejan el resultado en la memoria del
/// cartucho, con una firma al lado para saber que ya está.
fn check_sound(rom: &str) {
    const RUNNING: u8 = 0x80;
    let mut gb = load_rom(&format!("blargg/dmg_sound/{rom}"));
    while gb.cycles() < LIMIT_SECONDS * CLOCK_HZ {
        gb.run_frame();
        let signature = [0xA001, 0xA002, 0xA003].map(|address| gb.peek(address));
        let result = gb.peek(0xA000);
        if signature == [0xDE, 0xB0, 0x61] && result != RUNNING {
            let text: Vec<u8> = (0xA004..0xA400)
                .map(|address| gb.peek(address))
                .take_while(|&byte| byte != 0)
                .collect();
            assert_eq!(result, 0, "{rom}:\n{}", String::from_utf8_lossy(&text));
            return;
        }
    }
    panic!("{rom}: sin resultado tras {LIMIT_SECONDS} s emulados");
}

macro_rules! sound {
    ($($name:ident => $rom:literal),+ $(,)?) => {
        $(#[test] fn $name() { check_sound($rom); })+
    };
}

sound! {
    dmg_sound_01_registers => "rom_singles/01-registers.gb",
    dmg_sound_02_length => "rom_singles/02-len ctr.gb",
    dmg_sound_03_trigger => "rom_singles/03-trigger.gb",
    dmg_sound_04_sweep => "rom_singles/04-sweep.gb",
    dmg_sound_05_sweep_details => "rom_singles/05-sweep details.gb",
    dmg_sound_06_overflow_on_trigger => "rom_singles/06-overflow on trigger.gb",
    dmg_sound_07_length_sweep_sync => "rom_singles/07-len sweep period sync.gb",
    dmg_sound_08_length_during_power => "rom_singles/08-len ctr during power.gb",
    dmg_sound_09_wave_read_while_on => "rom_singles/09-wave read while on.gb",
    dmg_sound_10_wave_trigger_while_on => "rom_singles/10-wave trigger while on.gb",
    dmg_sound_11_registers_after_power => "rom_singles/11-regs after power.gb",
    dmg_sound_12_wave_write_while_on => "rom_singles/12-wave write while on.gb",
    dmg_sound_all_in_one => "dmg_sound.gb",
}
