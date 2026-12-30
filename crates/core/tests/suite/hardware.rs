use crate::common::{rom_with, run_program};
use dotmatrix_core::{CYCLES_PER_FRAME, GameBoy, SCREEN_HEIGHT, SCREEN_WIDTH};

const DIV: u16 = 0xFF04;
const IF: u16 = 0xFF0F;
const LY: u16 = 0xFF44;

/// `JR -2`: bucle infinito que no toca nada.
fn idle() -> GameBoy {
    GameBoy::new(rom_with(&[0x18, 0xFE], &[])).unwrap()
}

/// Avanza hasta que cambia el valor de `address` y devuelve el ciclo.
fn wait_for_change(gb: &mut GameBoy, address: u16) -> u64 {
    let before = gb.peek(address);
    for _ in 0..10_000 {
        gb.step();
        if gb.peek(address) != before {
            return gb.cycles();
        }
    }
    panic!("{address:04X} no cambia nunca");
}

#[test]
fn div_advances_every_256_cycles() {
    let mut gb = idle();
    let start = wait_for_change(&mut gb, DIV);
    for _ in 0..30 {
        wait_for_change(&mut gb, DIV);
    }
    // Cada salto dura 12 ciclos: ese es el margen de la medida.
    assert!((gb.cycles() - start).abs_diff(30 * 256) <= 12);
}

#[test]
fn vblank_comes_once_per_frame_after_line_143() {
    let mut gb = idle();
    let mut starts = Vec::new();
    for _ in 0..3 {
        // LY=153 dura solo 4 ciclos, así que se busca el paso de 143 a 144.
        loop {
            let before = gb.peek(LY);
            wait_for_change(&mut gb, LY);
            if (before, gb.peek(LY)) == (143, 144) {
                break;
            }
        }
        starts.push(gb.cycles());
        gb.step();
        assert_eq!(gb.peek(IF) & 1, 1);
    }
    for pair in starts.windows(2) {
        assert!((pair[1] - pair[0]).abs_diff(CYCLES_PER_FRAME) <= 12);
    }
}

#[test]
fn work_ram_is_mirrored_in_echo_ram() {
    // LD A,5A / LD (C123),A / LD A,(E123) / LD B,A
    let code = [
        0x3E, 0x5A, 0xEA, 0x23, 0xC1, 0xAF, 0xFA, 0x23, 0xE1, 0x4F, 0x40,
    ];
    let (gb, r) = run_program(&code, &[]);
    assert_eq!((r.c, gb.peek(0xE123)), (0x5A, 0x5A));
}

#[test]
fn peek_does_not_spend_time() {
    let gb = idle();
    let cycles = gb.cycles();
    for address in 0..=0xFFFF {
        gb.peek(address);
    }
    assert_eq!(gb.cycles(), cycles);
}

/// Pantalla entera del color 3 y un bucle de espera de unas 26 imágenes.
const BLACK_THEN_WAIT: [u8; 13] = [
    0x3E, 0xFF, 0xE0, 0x47, // LD A,FF / LDH (BGP),A
    0x01, 0x00, 0x00, 0x0B, 0x78, 0xB1, 0x20, 0xFB, // LD BC,0 / DEC BC, hasta 0
    0xAF, // XOR A
];

#[test]
fn background_uses_its_palette() {
    let mut gb = GameBoy::new(rom_with(&BLACK_THEN_WAIT, &[])).unwrap();
    for _ in 0..4 {
        gb.run_frame();
    }
    assert_eq!(gb.frame().len(), SCREEN_WIDTH * SCREEN_HEIGHT);
    assert!(gb.frame().iter().all(|&shade| shade == 3));
}

#[test]
fn turning_the_lcd_off_blanks_the_screen() {
    // Tras la espera: LDH (LCDC),A con A=0 y bucle infinito.
    let code = [&BLACK_THEN_WAIT[..], &[0xE0, 0x40, 0x18, 0xFE]].concat();
    let mut gb = GameBoy::new(rom_with(&code, &[])).unwrap();
    let mut was_black = false;
    for _ in 0..60 {
        gb.run_frame();
        was_black |= gb.frame().iter().all(|&shade| shade == 3);
    }
    assert!(was_black);
    assert!(gb.frame().iter().all(|&shade| shade == 0));
    assert_eq!(gb.peek(LY), 0);
}

#[test]
fn garbage_roms_never_panic() {
    for seed in 1..=150_u32 {
        // Generador xorshift: basura distinta en cada vuelta, pero repetible.
        let mut state = seed.wrapping_mul(0x9E37_79B9);
        let mut code = vec![0; 0x7000];
        for byte in &mut code {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            *byte = state as u8;
        }
        // Cada semilla prueba además un tipo de cartucho.
        let mapper = [0x00, 0x03, 0x06, 0x10, 0x1E][seed as usize % 5];
        let header: &[(usize, &[u8])] = &[(0x147, &[mapper]), (0x149, &[3])];
        let mut gb = GameBoy::new(rom_with(&code, header)).unwrap();
        for _ in 0..20 {
            gb.run_frame();
        }
        assert!(gb.frame().iter().all(|&shade| shade < 4), "semilla {seed}");
    }
}
