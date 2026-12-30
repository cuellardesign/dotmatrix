use dotmatrix_core::GameBoy;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Sustituye un archivo de forma que, pase lo que pase, quede entero el viejo o
/// el nuevo: escribe uno aparte y luego le cambia el nombre.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    let result = File::create(&temporary)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            // Hasta que no está en el disco de verdad no se toca el viejo.
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        // Si ni siquiera llegó a crearse, no hay nada que borrar.
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Comprobaciones seguidas con cambios tras las que se guarda aunque el juego
/// siga escribiendo.
const MAX_WAIT: u32 = 5;
/// Fallos seguidos antes de avisar: un antivirus puede bloquear uno suelto.
const FAILURES_TO_REPORT: u32 = 3;

/// El `.sav` que acompaña a un juego con pila.
pub struct BatteryFile {
    path: PathBuf,
    /// Lo que hay en el disco.
    saved: Vec<u8>,
    /// Lo que había en la comprobación anterior.
    seen: Vec<u8>,
    checks_waiting: u32,
    failures: u32,
}

impl BatteryFile {
    /// Carga la partida que haya junto a la ROM. No devuelve nada si el
    /// cartucho no tiene pila. `now` es la fecha en segundos desde 1970.
    pub fn open(rom: &Path, game: &mut GameBoy, now: u64) -> Result<Option<Self>, String> {
        if game.battery_ram().is_none() {
            return Ok(None);
        }
        let path = rom.with_extension("sav");
        match fs::read(&path) {
            Ok(saved) => game
                .load_battery(&saved, now)
                .map_err(|error| error.to_string())?,
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
        let ram = game.battery_ram().unwrap_or_default().to_vec();
        Ok(Some(Self {
            path,
            seen: ram.clone(),
            saved: ram,
            checks_waiting: 0,
            failures: 0,
        }))
    }

    /// Guarda si ha habido cambios y el juego ya ha dejado de escribir. Hay que
    /// llamarla cada segundo, más o menos. Si no se puede guardar, lo sigue
    /// intentando y solo da el error una vez.
    pub fn check(&mut self, game: &GameBoy, now: u64) -> Result<(), String> {
        let ram = game.battery_ram().unwrap_or_default();
        if ram == self.saved {
            self.checks_waiting = 0;
            return Ok(());
        }
        self.checks_waiting += 1;
        let settled = ram == self.seen;
        self.seen = ram.to_vec();
        if !settled && self.checks_waiting < MAX_WAIT {
            return Ok(());
        }
        match self.write(game, now) {
            Ok(()) => {
                self.failures = 0;
                Ok(())
            }
            Err(error) => {
                self.failures = self.failures.saturating_add(1);
                if self.failures == FAILURES_TO_REPORT {
                    Err(error)
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Última oportunidad, al cerrar o cambiar de juego.
    pub fn close(&mut self, game: &GameBoy, now: u64) -> Result<(), String> {
        let ram = game.battery_ram().unwrap_or_default();
        // Con reloj hay que apuntar la hora aunque la partida no haya cambiado.
        let has_clock = game.battery(now).is_some_and(|all| all.len() > ram.len());
        if ram == self.saved && !has_clock {
            return Ok(());
        }
        self.write(game, now)
    }

    fn write(&mut self, game: &GameBoy, now: u64) -> Result<(), String> {
        let battery = game.battery(now).unwrap_or_default();
        write_atomic(&self.path, &battery).map_err(|error| error.to_string())?;
        self.saved = game.battery_ram().unwrap_or_default().to_vec();
        self.checks_waiting = 0;
        Ok(())
    }
}
