use crate::common::{rom_with, run_to_breakpoint};
use dotmatrix_core::{Button, GameBoy};

const IF: u16 = 0xFF0F;
const JOYPAD: u8 = 0x10;

/// Elige una mitad del mando y la copia sin parar en B.
fn reading(select: u8) -> GameBoy {
    let code = [0x3E, select, 0xE0, 0x00, 0xF0, 0x00, 0x47, 0x18, 0xFB];
    GameBoy::new(rom_with(&code, &[])).unwrap()
}

fn read_after(gb: &mut GameBoy, presses: &[(Button, bool)]) -> u8 {
    for &(button, pressed) in presses {
        gb.set_button(button, pressed);
    }
    gb.run_frame();
    gb.registers().b
}

#[test]
fn action_buttons_read_as_zero_when_pressed() {
    let mut gb = reading(0x10);
    assert_eq!(read_after(&mut gb, &[]), 0xDF);
    assert_eq!(read_after(&mut gb, &[(Button::A, true)]), 0xDE);
    assert_eq!(read_after(&mut gb, &[(Button::Start, true)]), 0xD6);
    assert_eq!(read_after(&mut gb, &[(Button::A, false)]), 0xD7);
    // La cruceta está en la otra mitad: aquí no se ve.
    assert_eq!(read_after(&mut gb, &[(Button::Down, true)]), 0xD7);
}

#[test]
fn directions_have_their_own_half() {
    let mut gb = reading(0x20);
    assert_eq!(read_after(&mut gb, &[(Button::Up, true)]), 0xEB);
    assert_eq!(read_after(&mut gb, &[(Button::B, true)]), 0xEB);
}

#[test]
fn opposite_directions_cancel_out() {
    // La cruceta real no deja pulsarlas a la vez, y hay juegos que se rompen.
    let mut gb = reading(0x20);
    let both = [(Button::Left, true), (Button::Right, true)];
    assert_eq!(read_after(&mut gb, &both), 0xEF);
    assert_eq!(read_after(&mut gb, &[(Button::Left, false)]), 0xEE);
}

#[test]
fn pressing_requests_an_interrupt_only_if_that_half_is_selected() {
    let mut gb = reading(0x10);
    gb.run_frame();
    gb.set_button(Button::Down, true);
    assert_eq!(gb.peek(IF) & JOYPAD, 0);
    gb.set_button(Button::B, true);
    assert_eq!(gb.peek(IF) & JOYPAD, JOYPAD);
}

#[test]
fn a_button_wakes_the_console_from_stop() {
    // Elige los botones / STOP / LD B,5 / fin
    let code = [0x3E, 0x10, 0xE0, 0x00, 0x10, 0x00, 0x06, 0x05, 0x40];
    let mut gb = GameBoy::new(rom_with(&code, &[])).unwrap();
    assert!(run_to_breakpoint(&mut gb, 1).is_err());
    gb.set_button(Button::A, true);
    assert_eq!(run_to_breakpoint(&mut gb, 2).unwrap().b, 5);
}
