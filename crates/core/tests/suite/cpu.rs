use crate::common::{rom_with, run_program};
use dotmatrix_core::GameBoy;

/// Deja pedida y habilitada la interrupción VBlank, con B a cero.
const REQUEST_VBLANK: [u8; 8] = [0x3E, 0x01, 0xE0, 0xFF, 0xE0, 0x0F, 0x06, 0x00];
/// Manejador en 0x40: guarda B en C y vuelve.
const SAVE_B_IN_C: (usize, &[u8]) = (0x40, &[0x48, 0xD9]);

fn after_request(tail: &[u8]) -> Vec<u8> {
    [&REQUEST_VBLANK, tail].concat()
}

#[test]
fn halt_bug_reads_the_next_byte_twice() {
    // DI estaba puesto y hay una interrupción pendiente: INC B se ejecuta dos veces.
    let (_, r) = run_program(&after_request(&[0xF3, 0x76, 0x04, 0x40]), &[]);
    assert_eq!(r.b, 2);
}

#[test]
fn ei_takes_effect_after_the_following_instruction() {
    let (_, r) = run_program(&after_request(&[0xFB, 0x04, 0x04, 0x40]), &[SAVE_B_IN_C]);
    assert_eq!((r.b, r.c), (2, 1));
}

#[test]
fn di_right_after_ei_cancels_it() {
    let (_, r) = run_program(
        &after_request(&[0x0E, 0x77, 0xFB, 0xF3, 0x04, 0x04, 0x40]),
        &[SAVE_B_IN_C],
    );
    assert_eq!((r.b, r.c), (2, 0x77));
}

#[test]
fn illegal_opcode_locks_the_cpu_but_not_the_clock() {
    let mut gb = GameBoy::new(rom_with(&[0xD3, 0x04, 0x04], &[])).unwrap();
    for _ in 0..3 {
        gb.step();
    }
    let (locked, cycles) = (gb.registers(), gb.cycles());
    assert_eq!(locked.pc, 0x151);
    for _ in 0..100 {
        gb.step();
    }
    assert_eq!(gb.registers(), locked);
    assert_eq!(gb.cycles(), cycles + 400);
}

#[test]
fn no_opcode_panics() {
    for opcode in 0..=0xFF {
        for operand in [0x00, 0x7F, 0x80, 0xFF] {
            let mut gb = GameBoy::new(rom_with(&[opcode, operand, operand], &[])).unwrap();
            for _ in 0..2_000 {
                gb.step();
            }
            assert!(
                gb.cycles() >= 8_000,
                "opcode {opcode:02X} no avanza el reloj"
            );
        }
    }
}

#[test]
fn same_rom_gives_the_same_run() {
    let rom = rom_with(&[0xF0, 0x04, 0x80, 0x47, 0x18, 0xFA], &[]);
    let (mut one, mut two) = (
        GameBoy::new(rom.clone()).unwrap(),
        GameBoy::new(rom).unwrap(),
    );
    for _ in 0..50_000 {
        one.step();
        two.step();
        assert_eq!(one.registers(), two.registers());
    }
    assert_ne!(
        one.registers().a,
        0x01,
        "el programa tiene que haber hecho algo"
    );
    assert_eq!(one.cycles(), two.cycles());
}
