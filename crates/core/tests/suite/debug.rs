//! Lo que usan el rebobinado y el depurador.

use crate::common::{load_rom, rom_with};
use dotmatrix_core::{Button, GameBoy, Rewind, disassemble};

fn press(gb: &mut GameBoy, buttons: &[Button]) {
    for button in Button::ALL {
        gb.set_button(button, buttons.contains(&button));
    }
}

#[test]
fn rewinding_visits_the_same_states_backwards() {
    let mut gb = load_rom("blargg/dmg_sound/dmg_sound.gb");
    let mut rewind = Rewind::new(64 << 20);
    let mut past = Vec::new();
    for frame in 0..95 {
        let held: &[Button] = if frame % 7 < 3 {
            &[Button::A, Button::Up]
        } else {
            &[]
        };
        press(&mut gb, held);
        past.push(gb.save_state());
        rewind.record(&gb, held);
        gb.run_frame();
    }
    let end = gb.save_state();
    for (frame, expected) in past.iter().enumerate().rev() {
        assert!(rewind.back(&mut gb), "no llega a la imagen {frame}");
        // Los botones pulsados se ponen al avanzar: se igualan para comparar.
        press(
            &mut gb,
            if frame % 7 < 3 {
                &[Button::A, Button::Up]
            } else {
                &[]
            },
        );
        assert!(
            gb.save_state() == *expected,
            "distinta en la imagen {frame}"
        );
    }
    assert!(!rewind.back(&mut gb), "no hay nada antes del principio");
    // Y volver a avanzar acaba en el mismo sitio, byte a byte.
    for frame in 0..95 {
        press(
            &mut gb,
            if frame % 7 < 3 {
                &[Button::A, Button::Up]
            } else {
                &[]
            },
        );
        gb.run_frame();
    }
    assert!(gb.save_state() == end);
}

#[test]
fn rewind_memory_has_a_limit_and_forgets_the_oldest() {
    let mut gb = load_rom("dmg-acid2/dmg-acid2.gb");
    let limit = gb.save_state().len() * 5;
    let mut rewind = Rewind::new(limit);
    for _ in 0..300 {
        rewind.record(&gb, &[]);
        gb.run_frame();
    }
    assert!(rewind.bytes() <= limit);
    let steps = std::iter::from_fn(|| rewind.back(&mut gb).then_some(())).count();
    assert!((30..=50).contains(&steps), "{steps}");
}

#[test]
fn rewinding_works_after_moving_by_hand() {
    let mut gb = load_rom("dmg-acid2/dmg-acid2.gb");
    let mut rewind = Rewind::new(64 << 20);
    rewind.record(&gb, &[]);
    gb.run_frame();
    gb.step();
    rewind.cut();
    let moved = gb.save_state();
    rewind.record(&gb, &[]);
    gb.run_frame();
    assert!(rewind.back(&mut gb));
    assert!(gb.save_state() == moved);
}

#[test]
fn stopping_and_going_on_does_not_change_the_game() {
    let mut free = load_rom("dmg-acid2/dmg-acid2.gb");
    let mut stopped = free.clone();
    let end = free.cycles() + 40_000;
    while free.cycles() < end {
        free.step();
    }
    let mut stops = 0;
    while stopped.cycles() < end {
        stopped.step();
        stops += 1;
        for address in [0x8000, 0xFF44, 0xC000] {
            stopped.peek(address);
        }
    }
    assert!(stops > 100 && free.save_state() == stopped.save_state());
}

#[test]
fn a_frame_can_be_stopped_at_an_address() {
    // 0150: INC A; NOP; JR -4
    let mut gb = GameBoy::new(rom_with(&[0x3C, 0x00, 0x18, 0xFC], &[])).unwrap();
    assert!(gb.run_frame_until(|gb| gb.registers().pc == 0x151));
    let first = gb.registers();
    assert_eq!(first.pc, 0x151);
    // Al seguir no se queda clavado en el mismo sitio.
    assert!(gb.run_frame_until(|gb| gb.registers().pc == 0x151));
    assert_eq!(gb.registers().a, first.a.wrapping_add(1));
    assert!(!gb.run_frame_until(|_| false));
}

#[test]
fn instructions_are_written_as_in_the_manuals() {
    for (bytes, text) in [
        (&[0x00][..], "NOP"),
        (&[0x01, 0x34, 0x12], "LD BC,$1234"),
        (&[0x08, 0x00, 0xC0], "LD ($C000),SP"),
        (&[0x18, 0xFE], "JR $0100"),
        (&[0x20, 0x02], "JR NZ,$0104"),
        (&[0x22], "LD (HL+),A"),
        (&[0x3A], "LD A,(HL-)"),
        (&[0x36, 0x7F], "LD (HL),$7F"),
        (&[0x34], "INC (HL)"),
        (&[0x07], "RLCA"),
        (&[0x46], "LD B,(HL)"),
        (&[0x76], "HALT"),
        (&[0x86], "ADD A,(HL)"),
        (&[0xA8], "XOR B"),
        (&[0xC4, 0x00, 0x40], "CALL NZ,$4000"),
        (&[0xC5], "PUSH BC"),
        (&[0xF1], "POP AF"),
        (&[0xD9], "RETI"),
        (&[0xE0, 0x44], "LDH ($FF44),A"),
        (&[0xF2], "LDH A,(C)"),
        (&[0xE8, 0xFB], "ADD SP,-5"),
        (&[0xF8, 0x05], "LD HL,SP+5"),
        (&[0xFE, 0x90], "CP $90"),
        (&[0xEF], "RST $28"),
        (&[0xCB, 0x37], "SWAP A"),
        (&[0xCB, 0x7E], "BIT 7,(HL)"),
        (&[0xD3], "DB $D3"),
    ] {
        let read = |address: u16| {
            bytes
                .get(usize::from(address) - 0x100)
                .copied()
                .unwrap_or(0)
        };
        let line = disassemble(read, 0x100);
        assert_eq!(
            (line.text.as_str(), usize::from(line.length)),
            (text, bytes.len())
        );
    }
}
