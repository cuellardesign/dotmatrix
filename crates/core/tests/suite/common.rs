use dotmatrix_core::{GameBoy, Registers};
use std::path::Path;

/// Ciclos de reloj por segundo de una Game Boy original.
pub const CLOCK_HZ: u64 = 4_194_304;

const LD_B_B: u8 = 0x40;

pub fn load_rom(relative: &str) -> GameBoy {
    try_load_rom(relative).unwrap_or_else(|error| panic!("{relative}: {error}"))
}

/// Carga una ROM de `test-roms/`. Si falta el archivo, la prueba falla siempre;
/// si el núcleo no admite el cartucho, devuelve el motivo.
pub fn try_load_rom(relative: &str) -> Result<GameBoy, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-roms")
        .join(relative);
    let rom = std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "FALTA LA ROM DE PRUEBA {} ({error}). Descarga c-sp/game-boy-test-roms v7.0 en test-roms/; ver README.md",
            path.display()
        )
    });
    GameBoy::new(rom).map_err(|error| error.to_string())
}

/// Ejecuta hasta que el siguiente opcode sea `LD B,B`, la señal de fin.
pub fn run_to_breakpoint(gb: &mut GameBoy, seconds: u64) -> Result<Registers, String> {
    while gb.cycles() < seconds * CLOCK_HZ {
        let registers = gb.registers();
        if gb.peek(registers.pc) == LD_B_B {
            return Ok(registers);
        }
        gb.step();
    }
    Err(format!(
        "sin terminar tras {seconds} s emulados, PC={:04X}",
        gb.registers().pc
    ))
}

/// ROM mínima de 32 KB: `code` arranca en 0x150 y `patches` se copian donde digan.
pub fn rom_with(code: &[u8], patches: &[(usize, &[u8])]) -> Vec<u8> {
    let mut rom = vec![0; 0x8000];
    rom[0x100..0x104].copy_from_slice(&[0x00, 0xC3, 0x50, 0x01]);
    rom[0x150..0x150 + code.len()].copy_from_slice(code);
    for (address, bytes) in patches {
        rom[*address..*address + bytes.len()].copy_from_slice(bytes);
    }
    rom
}

pub fn run_program(code: &[u8], patches: &[(usize, &[u8])]) -> (GameBoy, Registers) {
    let mut gb = GameBoy::new(rom_with(code, patches)).expect("la ROM mínima es válida");
    let registers = run_to_breakpoint(&mut gb, 1).expect("el programa llega a LD B,B");
    (gb, registers)
}
