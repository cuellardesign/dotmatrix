use dotmatrix_core::GameBoy;
use dotmatrix_desktop::{BatteryFile, write_atomic};
use std::path::PathBuf;

/// Cartucho con pila que va sumando uno a A000 mientras B valga distinto de 0:
/// deja `writes` en A000 y se para.
fn game(writes: u8) -> GameBoy {
    let code = [
        0x3E, 0x0A, 0xEA, 0x00, 0x00, 0x3E, writes, 0xEA, 0x00, 0xA0, 0x18, 0xFE,
    ];
    let mut rom = vec![0; 0x8000];
    rom[0x100..0x104].copy_from_slice(&[0x00, 0xC3, 0x50, 0x01]);
    rom[0x150..0x150 + code.len()].copy_from_slice(&code);
    rom[0x147] = 0x03;
    rom[0x149] = 2;
    GameBoy::new(rom).unwrap()
}

/// Carpeta vacía propia de cada prueba.
fn folder(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn replaces_a_file_without_leaving_rubbish() {
    let folder = folder("atomic");
    let path = folder.join("a.sav");
    write_atomic(&path, b"uno").unwrap();
    write_atomic(&path, b"dos").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"dos");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    assert!(write_atomic(&folder.join("no/existe.sav"), b"x").is_err());
}

#[test]
fn a_game_is_saved_once_it_stops_writing() {
    let folder = folder("saving");
    let rom = folder.join("juego.gb");
    let save = folder.join("juego.sav");
    let mut gb = game(7);
    let mut battery = BatteryFile::open(&rom, &mut gb, 0).unwrap().unwrap();
    battery.check(&gb, 0).unwrap();
    assert!(!save.exists(), "sin cambios no se crea nada");
    gb.run_frame();
    battery.check(&gb, 0).unwrap();
    assert!(!save.exists(), "puede estar a medio escribir");
    battery.check(&gb, 0).unwrap();
    assert_eq!(std::fs::read(&save).unwrap()[0], 7);

    let mut later = game(9);
    BatteryFile::open(&rom, &mut later, 0).unwrap().unwrap();
    assert_eq!(later.battery_ram().unwrap()[0], 7);
}

#[test]
fn closing_saves_at_once() {
    let folder = folder("closing");
    let rom = folder.join("juego.gb");
    let mut gb = game(3);
    let mut battery = BatteryFile::open(&rom, &mut gb, 0).unwrap().unwrap();
    gb.run_frame();
    battery.close(&gb, 0).unwrap();
    assert_eq!(std::fs::read(folder.join("juego.sav")).unwrap()[0], 3);
}

#[test]
fn a_foreign_save_is_never_overwritten() {
    let folder = folder("foreign");
    let rom = folder.join("juego.gb");
    let save = folder.join("juego.sav");
    std::fs::write(&save, b"otra cosa").unwrap();
    assert!(BatteryFile::open(&rom, &mut game(1), 0).is_err());
    assert_eq!(std::fs::read(&save).unwrap(), b"otra cosa");
}

#[test]
fn a_save_that_cannot_be_written_is_reported_once() {
    let folder = folder("blocked");
    let rom = folder.join("juego.gb");
    let mut gb = game(5);
    let mut battery = BatteryFile::open(&rom, &mut gb, 0).unwrap().unwrap();
    gb.run_frame();
    // Una carpeta con ese nombre impide escribir el archivo.
    std::fs::create_dir(folder.join("juego.sav")).unwrap();
    let errors = (0..20).filter(|_| battery.check(&gb, 0).is_err()).count();
    assert_eq!(errors, 1);
    // Cuando se puede, se guarda solo.
    std::fs::remove_dir(folder.join("juego.sav")).unwrap();
    battery.check(&gb, 0).unwrap();
    assert_eq!(std::fs::read(folder.join("juego.sav")).unwrap()[0], 5);
}
