//! ROMs que se juzgan mirando la pantalla: la imagen tiene que ser idéntica a
//! la de referencia, píxel a píxel.

use dotmatrix_cli::{decode_png, encode_png};
use dotmatrix_core::{GameBoy, SCREEN_WIDTH};
use std::path::{Path, PathBuf};

fn test_file(relative: &str) -> (PathBuf, Vec<u8>) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-roms")
        .join(relative);
    let bytes = std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "FALTA EL ARCHIVO DE PRUEBA {} ({error}); ver README.md",
            path.display()
        )
    });
    (path, bytes)
}

fn check(rom: &str, reference: &str, frames: u32) {
    let mut gb = GameBoy::new(test_file(rom).1).unwrap();
    for _ in 0..frames {
        gb.run_frame();
    }
    let expected = decode_png(&test_file(reference).1).unwrap();
    assert_eq!(expected.len(), gb.frame().len());
    let wrong: Vec<_> = (0..expected.len())
        .filter(|&i| expected[i] != gb.frame()[i])
        .collect();
    if let Some(first) = wrong.first() {
        let name = Path::new(rom).file_stem().unwrap().to_string_lossy();
        let output = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
        std::fs::write(&output, encode_png(gb.frame(), 1)).unwrap();
        panic!(
            "{rom}: {} píxeles distintos, el primero en x={} y={}. Captura: {}",
            wrong.len(),
            first % SCREEN_WIDTH,
            first / SCREEN_WIDTH,
            output.display()
        );
    }
}

#[test]
fn dmg_acid2() {
    check("dmg-acid2/dmg-acid2.gb", "dmg-acid2/dmg-acid2-dmg.png", 60);
}

#[test]
fn blargg_halt_bug() {
    check("blargg/halt_bug.gb", "blargg/halt_bug-dmg-cgb.png", 240);
}

#[test]
fn mooneye_sprite_priority() {
    check(
        "mooneye-test-suite/manual-only/sprite_priority.gb",
        "mooneye-test-suite/manual-only/sprite_priority-dmg.png",
        120,
    );
}

#[test]
fn png_survives_a_round_trip() {
    let mut gb = GameBoy::new(test_file("dmg-acid2/dmg-acid2.gb").1).unwrap();
    gb.run_frame();
    assert_eq!(decode_png(&encode_png(gb.frame(), 1)).unwrap(), gb.frame());
}
