use crate::common::{load_rom, rom_with, run_to_breakpoint};
use dotmatrix_core::{BatteryError, Button, GameBoy, StateError};

const DAY: u64 = 86_400;

/// Abre la RAM y escribe 5A en A001.
const WRITE_RAM: [u8; 11] = [
    0x3E, 0x0A, 0xEA, 0x00, 0x00, 0x3E, 0x5A, 0xEA, 0x01, 0xA0, 0x40,
];

fn cartridge(kind: u8, ram: u8) -> GameBoy {
    let header: &[(usize, &[u8])] = &[(0x147, &[kind]), (0x149, &[ram])];
    GameBoy::new(rom_with(&WRITE_RAM, header)).unwrap()
}

/// Todo lo que se puede ver u oír durante unas cuantas imágenes.
fn play(gb: &mut GameBoy, frames: u32) -> Vec<(Vec<u8>, Vec<[i16; 2]>)> {
    (0..frames)
        .map(|frame| {
            gb.set_button(Button::Start, frame % 40 < 5);
            gb.run_frame();
            (gb.frame().to_vec(), gb.audio().to_vec())
        })
        .collect()
}

#[test]
fn a_state_repeats_the_same_future() {
    for rom in [
        "blargg/dmg_sound/dmg_sound.gb",
        "dmg-acid2/dmg-acid2.gb",
        "blargg/cpu_instrs/cpu_instrs.gb",
        "mooneye-test-suite/emulator-only/mbc2/ram.gb",
        "mooneye-test-suite/emulator-only/mbc5/rom_1Mb.gb",
    ] {
        let mut gb = load_rom(rom);
        play(&mut gb, 200);
        let state = gb.save_state();
        let future = play(&mut gb, 600);
        let end = gb.save_state();
        // En la misma partida y en una consola recién encendida.
        for mut other in [gb.clone(), load_rom(rom)] {
            other.load_state(&state).unwrap();
            assert!(other.save_state() == state, "{rom}: no se relee igual");
            assert!(play(&mut other, 600) == future, "{rom}: el futuro cambia");
            assert!(other.save_state() == end, "{rom}: acaba distinto");
        }
    }
}

#[test]
fn a_state_restores_the_picture_at_once() {
    let mut gb = load_rom("dmg-acid2/dmg-acid2.gb");
    play(&mut gb, 30);
    let mut other = load_rom("dmg-acid2/dmg-acid2.gb");
    other.load_state(&gb.save_state()).unwrap();
    assert!(other.frame() == gb.frame() && gb.frame().contains(&3));
}

#[test]
fn bad_states_are_rejected_and_change_nothing() {
    let mut gb = cartridge(0x03, 2);
    gb.run_frame();
    let state = gb.save_state();
    let mut check = |bytes: &[u8], expected: StateError| {
        assert_eq!(gb.load_state(bytes), Err(expected));
        assert!(gb.save_state() == state);
    };
    check(b"", StateError::NotAState);
    check(b"esto no es un estado guardado", StateError::NotAState);
    let mut newer = state.clone();
    newer[4] = newer[4].wrapping_add(1);
    check(&newer, StateError::WrongVersion(u16::from(newer[4])));
    let other = cartridge(0x1B, 2).save_state();
    check(&other, StateError::OtherGame);
    check(&state[..state.len() - 1], StateError::Damaged);
    check(&[&state[..], &[0]].concat(), StateError::Damaged);
    for position in (14..state.len()).step_by(97) {
        let mut damaged = state.clone();
        damaged[position] ^= 0x10;
        check(&damaged, StateError::Damaged);
    }
}

#[test]
fn only_cartridges_with_a_battery_are_saved() {
    for kind in [0x00, 0x02, 0x05, 0x12, 0x1A] {
        assert_eq!(cartridge(kind, 2).battery(0), None, "{kind:02X}");
    }
    for (kind, size) in [
        (0x03, 0x2000),
        (0x06, 512),
        (0x13, 0x2000),
        (0x1B, 0x2000),
        (0x1E, 0x2000),
    ] {
        let mut gb = cartridge(kind, 2);
        run_to_breakpoint(&mut gb, 1).unwrap();
        let saved = gb.battery(0).unwrap();
        assert_eq!((saved.len(), saved[1] & 0x0F), (size, 0x0A), "{kind:02X}");
        assert_eq!(gb.battery_ram(), Some(&saved[..]));
        let mut fresh = cartridge(kind, 2);
        fresh.load_battery(&saved, 0).unwrap();
        assert_eq!(fresh.battery(0), Some(saved));
    }
}

#[test]
fn a_save_of_the_wrong_size_is_rejected() {
    let mut gb = cartridge(0x03, 2);
    let before = gb.battery(0);
    let error = BatteryError {
        expected: 0x2000,
        actual: 100,
    };
    assert_eq!(gb.load_battery(&[1; 100], 0), Err(error));
    assert_eq!(gb.battery(0), before);
}

/// Segundos, minutos, horas, día y banderas, tal como van en el archivo.
fn clock_of(gb: &GameBoy) -> Vec<u8> {
    let saved = gb.battery(0).unwrap();
    saved[0x2000..]
        .chunks(4)
        .take(5)
        .map(|word| word[0])
        .collect()
}

#[test]
fn the_clock_keeps_running_while_turned_off() {
    let mut gb = cartridge(0x10, 2);
    gb.advance_clock(DAY + 5);
    let saved = gb.battery(1_000_000).unwrap();
    // El formato que comparten los demás emuladores: RAM, diez números y la hora.
    assert_eq!(saved.len(), 0x2000 + 48);
    assert_eq!(saved[0x2000 + 40..], 1_000_000_u64.to_le_bytes());

    let mut later = cartridge(0x10, 2);
    later
        .load_battery(&saved, 1_000_000 + 2 * DAY + 60)
        .unwrap();
    assert_eq!(clock_of(&later), [5, 1, 0, 3, 0]);
    // Si alguien atrasa el reloj del ordenador, no se mueve.
    let mut earlier = cartridge(0x10, 2);
    earlier.load_battery(&saved, 5).unwrap();
    assert_eq!(clock_of(&earlier), [5, 0, 0, 1, 0]);
    // Una partida sin reloj, de otro emulador, también vale.
    earlier.load_battery(&saved[..0x2000], 5).unwrap();
}

#[test]
fn an_absurd_date_does_not_hang() {
    let mut gb = cartridge(0x10, 2);
    gb.advance_clock(u64::MAX);
    assert_eq!(clock_of(&gb)[4] & 0x80, 0x80);
    let mut gb = cartridge(0x10, 2);
    gb.advance_clock(3 * 512 * DAY + 7 * DAY + 9);
    assert_eq!(clock_of(&gb), [9, 0, 0, 7, 0x80]);
}
