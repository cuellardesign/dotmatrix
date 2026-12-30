use crate::common::{rom_with, run_program, run_to_breakpoint};
use dotmatrix_core::{CartridgeError, GameBoy};

fn error(rom: Vec<u8>) -> CartridgeError {
    GameBoy::new(rom).err().expect("esta ROM debe rechazarse")
}

#[test]
fn rejects_a_file_without_header() {
    assert_eq!(error(vec![]), CartridgeError::TooSmall { actual: 0 });
}

#[test]
fn rejects_a_truncated_rom() {
    // La cabecera promete 64 KB y el archivo tiene 32.
    assert_eq!(
        error(rom_with(&[], &[(0x148, &[0x01])])),
        CartridgeError::Truncated {
            declared: 0x1_0000,
            actual: 0x8000
        }
    );
}

#[test]
fn rejects_an_unsupported_mapper() {
    assert_eq!(
        error(rom_with(&[], &[(0x147, &[0xFC])])),
        CartridgeError::UnsupportedMapper(0xFC)
    );
}

#[test]
fn rejects_an_absurd_size_code() {
    assert_eq!(
        error(rom_with(&[], &[(0x148, &[0xFF])])),
        CartridgeError::InvalidHeader
    );
}

#[test]
fn cartridge_ram_needs_to_be_enabled() {
    // Escribe 0x5A en A000 con la RAM cerrada, la abre y escribe 0x3C.
    let code = [
        0x21, 0x00, 0xA0, 0x36, 0x5A, 0x46, // LD HL,A000 / LD (HL),5A / LD B,(HL)
        0x3E, 0x0A, 0xEA, 0x00, 0x00, // LD A,0A / LD (0000),A
        0x36, 0x3C, 0x4E, 0x40, // LD (HL),3C / LD C,(HL) / fin
    ];
    let (_, r) = run_program(&code, &[(0x147, &[0x03]), (0x149, &[0x02])]);
    assert_eq!((r.b, r.c), (0xFF, 0x3C));
}

/// Cartucho MBC3 con reloj y RAM.
const MBC3: &[(usize, &[u8])] = &[(0x147, &[0x10]), (0x149, &[0x03])];

/// Copia sin parar los cinco registros del reloj en C000.
const COPY_CLOCK: [u8; 34] = [
    0x3E, 0x0A, 0xEA, 0x00, 0x00, // abre RAM y reloj
    0xAF, 0xEA, 0x00, 0x60, 0x3C, 0xEA, 0x00, 0x60, // congela la hora: 0 y luego 1
    0x21, 0x00, 0xC0, 0x06, 0x08, // HL=C000, B=8
    0x78, 0xEA, 0x00, 0x40, 0xFA, 0x00, 0xA0, 0x22, // elige registro B y lo copia
    0x04, 0x78, 0xFE, 0x0D, 0x20, 0xF2, // hasta el 0C
    0x18, 0xE3,
];

fn clock() -> GameBoy {
    GameBoy::new(rom_with(&COPY_CLOCK, MBC3)).unwrap()
}

/// Segundos, minutos, horas, día y banderas.
fn time(gb: &mut GameBoy) -> [u8; 5] {
    gb.run_frame();
    std::array::from_fn(|i| gb.peek(0xC000 + i as u16))
}

#[test]
fn clock_runs_with_emulated_time() {
    let mut gb = clock();
    for _ in 0..125 {
        gb.run_frame();
    }
    assert_eq!(time(&mut gb), [2, 0, 0, 0, 0]);
}

#[test]
fn clock_can_be_moved_from_outside() {
    let mut gb = clock();
    gb.advance_clock(300 * 86_400 + 2 * 3_600 + 3 * 60 + 4);
    // El día 300 no cabe en un byte: el noveno bit va en las banderas.
    assert_eq!(time(&mut gb), [4, 3, 2, 44, 0x01]);
}

#[test]
fn clock_overflows_after_512_days() {
    let mut gb = clock();
    gb.advance_clock(512 * 86_400);
    assert_eq!(time(&mut gb), [0, 0, 0, 0, 0x80]);
}

#[test]
fn clock_stops_when_halted() {
    // Escribe 40 en las banderas antes de empezar a copiar.
    let halt = [
        0x3E, 0x0A, 0xEA, 0x00, 0x00, 0x3E, 0x0C, 0xEA, 0x00, 0x40, 0x3E, 0x40, 0xEA, 0x00, 0xA0,
    ];
    let code = [&halt[..], &COPY_CLOCK[..]].concat();
    let mut gb = GameBoy::new(rom_with(&code, MBC3)).unwrap();
    gb.run_frame();
    gb.advance_clock(90);
    assert_eq!(time(&mut gb), [0, 0, 0, 0, 0x40]);
}

#[test]
fn mbc3_switches_rom_banks() {
    // LD A,5 / LD (2000),A / LD A,(4000) / LD B,A, y lo mismo pidiendo el banco 0.
    let code = [
        0x3E, 0x05, 0xEA, 0x00, 0x20, 0xFA, 0x00, 0x40, 0x47, //
        0xAF, 0xEA, 0x00, 0x20, 0xFA, 0x00, 0x40, 0x4F, 0x40,
    ];
    let mut rom = rom_with(&code, &[(0x147, &[0x11]), (0x148, &[0x02])]);
    rom.resize(8 * 0x4000, 0);
    for bank in 1..8 {
        rom[bank * 0x4000] = bank as u8;
    }
    let mut gb = GameBoy::new(rom).unwrap();
    let r = run_to_breakpoint(&mut gb, 1).unwrap();
    assert_eq!((r.b, r.c), (5, 1));
}

#[test]
fn mbc3_ram_has_four_banks() {
    // Escribe 11 en el banco 0 y 22 en el 3; relee ambos en B y C.
    let code = [
        0x3E, 0x0A, 0xEA, 0x00, 0x00, 0x21, 0x00, 0x40, 0x11, 0x00, 0xA0, // HL=4000 DE=A000
        0x36, 0x00, 0x3E, 0x11, 0x12, 0x36, 0x03, 0x3E, 0x22, 0x12, //
        0x36, 0x00, 0x1A, 0x47, 0x36, 0x03, 0x1A, 0x4F, 0x40,
    ];
    let (_, r) = run_program(&code, MBC3);
    assert_eq!((r.b, r.c), (0x11, 0x22));
}
