use dotmatrix_core::{Button, SCREEN_HEIGHT, SCREEN_WIDTH};
use dotmatrix_desktop::{FrameClock, Input, Palette, Source, draw};
use std::time::{Duration, Instant};

const COLORS: Palette = Palette {
    shades: [10, 11, 12, 13],
    border: 99,
};

/// Imagen blanca con la esquina superior izquierda en negro.
fn frame() -> Vec<u8> {
    let mut frame = vec![0; SCREEN_WIDTH * SCREEN_HEIGHT];
    frame[0] = 3;
    frame
}

#[test]
fn pixels_stay_square_and_centered() {
    // Caben 2 veces de ancho y 3 de alto: manda la menor y sobra borde.
    let (width, height) = (SCREEN_WIDTH * 2 + 10, SCREEN_HEIGHT * 3);
    let mut buffer = vec![0; width * height];
    draw(&frame(), &COLORS, &mut buffer, width, height);
    let at = |x: usize, y: usize| buffer[y * width + x];
    let (left, top) = (5, SCREEN_HEIGHT / 2);
    assert_eq!((at(left - 1, top), at(left, top - 1)), (99, 99));
    for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        assert_eq!(at(left + x, top + y), 13);
    }
    assert_eq!((at(left + 2, top), at(left, top + 2)), (10, 10));
    assert_eq!(at(width - 6, height - top - 1), 10);
    assert_eq!(at(width - 5, height - top - 1), 99);
}

#[test]
fn a_tiny_window_does_not_break() {
    let mut buffer = vec![0; 30 * 20];
    draw(&frame(), &COLORS, &mut buffer, 30, 20);
    assert!(buffer.iter().all(|&pixel| pixel == 99));
}

#[test]
fn keeps_the_original_speed() {
    let start = Instant::now();
    let mut clock = FrameClock::new(start);
    // Se consulta cada milisegundo durante diez segundos.
    let frames: u32 = (0..=10_000)
        .map(|ms| clock.due(start + Duration::from_millis(ms)))
        .sum();
    // 59,7275 imágenes por segundo, no 60.
    assert_eq!(frames, 597);
}

#[test]
fn does_not_rush_after_a_long_stop() {
    let start = Instant::now();
    let mut clock = FrameClock::new(start);
    let later = start + Duration::from_secs(60);
    assert!(clock.due(later) <= 4);
    assert_eq!(clock.due(later), 0);
    assert!(clock.next() > later);
}

#[test]
fn a_button_held_twice_is_released_once() {
    let mut input = Input::default();
    assert!(input.set(Source::Keyboard, Button::A, true));
    // El mando también lo pulsa: el juego no nota nada nuevo.
    assert!(!input.set(Source::Gamepad, Button::A, true));
    assert!(!input.set(Source::Keyboard, Button::A, false));
    assert!(input.is_held(Button::A));
    assert!(input.set(Source::Gamepad, Button::A, false));
    assert!(!input.is_held(Button::A));
}

#[test]
fn losing_focus_releases_only_the_keyboard() {
    let mut input = Input::default();
    input.set(Source::Keyboard, Button::Left, true);
    input.set(Source::Gamepad, Button::B, true);
    input.release(Source::Keyboard);
    assert!(!input.is_held(Button::Left));
    assert!(input.is_held(Button::B));
}
