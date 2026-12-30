mod clock;

use crate::state::state;
use crate::state::{State, StateError, Stream, fingerprint};
use clock::Clock;
use std::fmt;
use std::sync::Arc;

const HEADER_END: usize = 0x150;
const ROM_BANK: usize = 0x4000;
const RAM_BANK: usize = 0x2000;
const MBC2_RAM: usize = 512;
/// Lo que se lee cuando no contesta nadie.
const OPEN_BUS: u8 = 0xFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CartridgeError {
    /// El archivo es más corto que la cabecera.
    TooSmall { actual: usize },
    /// La cabecera promete más datos de los que hay.
    Truncated { declared: usize, actual: usize },
    /// Chip de cartucho que aún no se emula.
    UnsupportedMapper(u8),
    /// Los códigos de tamaño de la cabecera no existen.
    InvalidHeader,
}

impl fmt::Display for CartridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooSmall { actual } => {
                write!(f, "no es una ROM de Game Boy: solo tiene {actual} bytes")
            }
            Self::Truncated { declared, actual } => write!(
                f,
                "la ROM está incompleta: debería tener {declared} bytes y tiene {actual}"
            ),
            Self::UnsupportedMapper(code) => {
                write!(f, "tipo de cartucho no compatible todavía: {code:#04X}")
            }
            Self::InvalidHeader => write!(f, "la cabecera de la ROM está dañada"),
        }
    }
}

impl std::error::Error for CartridgeError {}

/// La partida guardada no es de este cartucho.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryError {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for BatteryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "la partida guardada no es de este juego: tiene {} bytes y debería tener {}",
            self.actual, self.expected
        )
    }
}

impl std::error::Error for BatteryError {}

#[derive(Clone)]
enum Mapper {
    None,
    Mbc1(Mbc1),
    Mbc2(Mbc2),
    Mbc3(Mbc3),
    Mbc5(Mbc5),
}

#[derive(Clone)]
struct Mbc1 {
    ram_enabled: bool,
    /// Registro de 5 bits; el 0 se convierte en 1.
    bank_low: u8,
    /// Registro de 2 bits: banco de RAM o parte alta del de ROM.
    bank_high: u8,
    advanced_mode: bool,
    /// Dónde encaja `bank_high`: 5, o 4 en los cartuchos multijuego.
    high_shift: u8,
}

impl Mbc1 {
    fn high_rom_bits(&self) -> usize {
        usize::from(self.bank_high) << self.high_shift
    }

    fn lower_rom_bank(&self) -> usize {
        if self.advanced_mode {
            self.high_rom_bits()
        } else {
            0
        }
    }

    fn upper_rom_bank(&self) -> usize {
        let low = self.bank_low & ((1 << self.high_shift) - 1);
        self.high_rom_bits() | usize::from(low)
    }

    fn ram_bank(&self) -> usize {
        if self.advanced_mode {
            usize::from(self.bank_high)
        } else {
            0
        }
    }

    fn write(&mut self, address: u16, value: u8) {
        match address {
            0x0000..=0x1FFF => self.ram_enabled = value & 0x0F == 0x0A,
            0x2000..=0x3FFF => self.bank_low = (value & 0x1F).max(1),
            0x4000..=0x5FFF => self.bank_high = value & 0x03,
            _ => self.advanced_mode = value & 0x01 != 0,
        }
    }
}

/// Hasta 16 bancos y 512 medios bytes de RAM dentro del propio chip.
#[derive(Clone)]
struct Mbc2 {
    ram_enabled: bool,
    rom_bank: u8,
}

impl Mbc2 {
    fn write(&mut self, address: u16, value: u8) {
        // Un solo cable de la dirección decide qué registro se escribe.
        match address {
            0x0000..=0x3FFF if address & 0x0100 == 0 => self.ram_enabled = value & 0x0F == 0x0A,
            0x0000..=0x3FFF => self.rom_bank = (value & 0x0F).max(1),
            _ => {}
        }
    }
}

/// Hasta 2 MB (4 en su última versión), con reloj opcional.
#[derive(Clone)]
struct Mbc3 {
    ram_enabled: bool,
    rom_bank: u8,
    /// De 0 a 7, banco de RAM; de 8 a 12, registro del reloj.
    selected: u8,
    clock: Option<Clock>,
}

impl Mbc3 {
    /// Registro del reloj elegido, si lo hay.
    fn clock_register(&self) -> Option<u8> {
        self.selected.checked_sub(0x08)
    }

    fn write(&mut self, address: u16, value: u8) {
        match address {
            0x0000..=0x1FFF => self.ram_enabled = value & 0x0F == 0x0A,
            0x2000..=0x3FFF => self.rom_bank = value.max(1),
            0x4000..=0x5FFF if value <= 0x0C => self.selected = value,
            0x6000..=0x7FFF => {
                if let Some(clock) = &mut self.clock {
                    clock.write_latch(value);
                }
            }
            _ => {}
        }
    }
}

/// Hasta 8 MB. Es el único que deja poner el banco 0 en la mitad alta.
#[derive(Clone)]
struct Mbc5 {
    ram_enabled: bool,
    rom_bank: u16,
    ram_bank: u8,
    /// Con vibración, un bit del banco de RAM mueve el motor.
    has_rumble: bool,
}

impl Mbc5 {
    fn write(&mut self, address: u16, value: u8) {
        match address {
            0x0000..=0x1FFF => self.ram_enabled = value == 0x0A,
            0x2000..=0x2FFF => self.rom_bank = self.rom_bank & 0x100 | u16::from(value),
            0x3000..=0x3FFF => {
                self.rom_bank = self.rom_bank & 0x0FF | u16::from(value & 1) << 8;
            }
            0x4000..=0x5FFF => {
                self.ram_bank = value & if self.has_rumble { 0x07 } else { 0x0F };
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
pub struct Cartridge {
    /// Compartida: copiar la consola no copia el juego.
    rom: Arc<[u8]>,
    rom_id: u64,
    ram: Vec<u8>,
    has_battery: bool,
    mapper: Mapper,
}

impl Cartridge {
    pub fn new(rom: Vec<u8>) -> Result<Self, CartridgeError> {
        let actual = rom.len();
        if actual < HEADER_END {
            return Err(CartridgeError::TooSmall { actual });
        }
        let mapper = match rom[0x147] {
            0x00 | 0x08 | 0x09 => Mapper::None,
            0x01..=0x03 => Mapper::Mbc1(Mbc1 {
                ram_enabled: false,
                bank_low: 1,
                bank_high: 0,
                advanced_mode: false,
                high_shift: if is_multicart(&rom) { 4 } else { 5 },
            }),
            0x05 | 0x06 => Mapper::Mbc2(Mbc2 {
                ram_enabled: false,
                rom_bank: 1,
            }),
            code @ 0x0F..=0x13 => Mapper::Mbc3(Mbc3 {
                ram_enabled: false,
                rom_bank: 1,
                selected: 0,
                clock: (code <= 0x10).then(Clock::new),
            }),
            code @ 0x19..=0x1E => Mapper::Mbc5(Mbc5 {
                ram_enabled: false,
                rom_bank: 1,
                ram_bank: 0,
                has_rumble: code >= 0x1C,
            }),
            code => return Err(CartridgeError::UnsupportedMapper(code)),
        };
        let declared = match rom[0x148] {
            code @ 0..=8 => (2 * ROM_BANK) << code,
            _ => return Err(CartridgeError::InvalidHeader),
        };
        if actual < declared {
            return Err(CartridgeError::Truncated { declared, actual });
        }
        let ram_size = match rom[0x149] {
            // La cabecera del MBC2 no cuenta la RAM que lleva dentro.
            _ if matches!(mapper, Mapper::Mbc2(_)) => MBC2_RAM,
            0 => 0,
            1 => RAM_BANK / 4,
            2 => RAM_BANK,
            3 => 4 * RAM_BANK,
            4 => 16 * RAM_BANK,
            5 => 8 * RAM_BANK,
            _ => return Err(CartridgeError::InvalidHeader),
        };
        Ok(Self {
            has_battery: matches!(
                rom[0x147],
                0x03 | 0x06 | 0x09 | 0x0F | 0x10 | 0x13 | 0x1B | 0x1E
            ),
            rom_id: fingerprint(&rom),
            rom: rom.into(),
            ram: vec![0; ram_size],
            mapper,
        })
    }

    /// Avanza un ciclo de máquina: solo lo nota el reloj, si hay.
    pub fn tick(&mut self) {
        if let Mapper::Mbc3(Mbc3 {
            clock: Some(clock), ..
        }) = &mut self.mapper
        {
            clock.tick();
        }
    }

    pub fn advance_clock(&mut self, seconds: u64) {
        if let Some(clock) = self.clock_mut() {
            clock.advance(seconds);
        }
    }

    fn clock(&self) -> Option<&Clock> {
        match &self.mapper {
            Mapper::Mbc3(mbc) => mbc.clock.as_ref(),
            _ => None,
        }
    }

    fn clock_mut(&mut self) -> Option<&mut Clock> {
        match &mut self.mapper {
            Mapper::Mbc3(mbc) => mbc.clock.as_mut(),
            _ => None,
        }
    }

    /// Identifica la ROM en los estados guardados.
    pub fn rom_id(&self) -> u64 {
        self.rom_id
    }

    /// La memoria que una pila mantiene viva con la consola apagada.
    pub fn battery_ram(&self) -> Option<&[u8]> {
        self.has_battery.then_some(&self.ram[..])
    }

    /// Partida en el formato `.sav` habitual: la RAM y, si hay reloj, sus diez
    /// registros y la fecha en segundos desde 1970.
    pub fn battery(&self, now: u64) -> Option<Vec<u8>> {
        let mut saved = self.battery_ram()?.to_vec();
        if let Some(clock) = self.clock() {
            for register in clock.registers().into_iter().flatten() {
                saved.extend(u32::from(register).to_le_bytes());
            }
            saved.extend(now.to_le_bytes());
        }
        Some(saved)
    }

    pub fn load_battery(&mut self, saved: &[u8], now: u64) -> Result<(), BatteryError> {
        let expected = self.battery_ram().map_or(0, <[u8]>::len);
        let error = BatteryError {
            expected,
            actual: saved.len(),
        };
        let Some((ram, footer)) = saved.split_at_checked(expected) else {
            return Err(error);
        };
        match (footer.len(), self.clock_mut()) {
            (0, _) => {}
            // Hay emuladores que guardan la fecha en 4 bytes y otros en 8.
            (44 | 48, Some(clock)) => {
                let (registers, date) = footer.split_at(40);
                let register = |index: usize| registers[4 * index];
                clock.set_registers([
                    std::array::from_fn(register),
                    std::array::from_fn(|index| register(5 + index)),
                ]);
                let saved_at = date
                    .iter()
                    .rfold(0, |date, &byte| date << 8 | u64::from(byte));
                clock.advance(now.saturating_sub(saved_at));
            }
            _ => return Err(error),
        }
        self.ram[..expected].copy_from_slice(ram);
        Ok(())
    }

    pub fn read_rom(&self, address: u16) -> u8 {
        let upper_half = address >= 0x4000;
        let bank = match (&self.mapper, upper_half) {
            (Mapper::None, _) => usize::from(upper_half),
            (Mapper::Mbc1(mbc), false) => mbc.lower_rom_bank(),
            (_, false) => 0,
            (Mapper::Mbc1(mbc), true) => mbc.upper_rom_bank(),
            (Mapper::Mbc2(mbc), true) => usize::from(mbc.rom_bank),
            (Mapper::Mbc3(mbc), true) => usize::from(mbc.rom_bank),
            (Mapper::Mbc5(mbc), true) => usize::from(mbc.rom_bank),
        };
        let offset = usize::from(address) % ROM_BANK;
        self.rom[(bank * ROM_BANK + offset) % self.rom.len()]
    }

    /// Escribir en la zona de ROM no la cambia: da órdenes al chip del cartucho.
    pub fn write_rom(&mut self, address: u16, value: u8) {
        match &mut self.mapper {
            Mapper::None => {}
            Mapper::Mbc1(mbc) => mbc.write(address, value),
            Mapper::Mbc2(mbc) => mbc.write(address, value),
            Mapper::Mbc3(mbc) => mbc.write(address, value),
            Mapper::Mbc5(mbc) => mbc.write(address, value),
        }
    }

    pub fn read_ram(&self, address: u16) -> u8 {
        if let Mapper::Mbc3(mbc) = &self.mapper
            && mbc.ram_enabled
            && let (Some(register), Some(clock)) = (mbc.clock_register(), &mbc.clock)
        {
            return clock.read(register);
        }
        let value = self
            .ram_index(address)
            .map_or(OPEN_BUS, |index| self.ram[index]);
        match self.mapper {
            // Solo existen los cuatro bits bajos.
            Mapper::Mbc2(_) => value | 0xF0,
            _ => value,
        }
    }

    pub fn write_ram(&mut self, address: u16, value: u8) {
        if let Mapper::Mbc3(mbc) = &mut self.mapper
            && mbc.ram_enabled
            && let (Some(register), Some(clock)) = (mbc.clock_register(), &mut mbc.clock)
        {
            clock.write(register, value);
        } else if let Some(index) = self.ram_index(address) {
            self.ram[index] = value;
        }
    }

    /// Posición en la RAM, o nada si no hay o está cerrada.
    fn ram_index(&self, address: u16) -> Option<usize> {
        let bank = match &self.mapper {
            Mapper::None => 0,
            Mapper::Mbc1(mbc) if mbc.ram_enabled => mbc.ram_bank(),
            Mapper::Mbc2(mbc) if mbc.ram_enabled => 0,
            Mapper::Mbc3(mbc) if mbc.ram_enabled && mbc.clock_register().is_none() => {
                usize::from(mbc.selected)
            }
            Mapper::Mbc5(mbc) if mbc.ram_enabled => usize::from(mbc.ram_bank),
            _ => return None,
        };
        let offset = usize::from(address) % RAM_BANK;
        (bank * RAM_BANK + offset).checked_rem(self.ram.len())
    }
}

/// Los cartuchos multijuego de 1 MB repiten la cabecera en el banco 0x10.
fn is_multicart(rom: &[u8]) -> bool {
    const LOGO: std::ops::Range<usize> = 0x104..0x134;
    const SECOND_GAME: usize = 0x10 * ROM_BANK;
    rom.len() == 64 * ROM_BANK && rom[LOGO] == rom[SECOND_GAME + LOGO.start..SECOND_GAME + LOGO.end]
}

state!(struct Mbc1 { ram_enabled, bank_low, bank_high, advanced_mode } skip { high_shift });

state!(struct Mbc2 { ram_enabled, rom_bank });

state!(struct Mbc5 { ram_enabled, rom_bank, ram_bank } skip { has_rumble });

/// Que haya reloj o no lo decide la ROM, así que no se guarda.
impl State for Mbc3 {
    fn sync(&mut self, stream: &mut Stream<'_>) -> Result<(), StateError> {
        self.ram_enabled.sync(stream)?;
        self.rom_bank.sync(stream)?;
        self.selected.sync(stream)?;
        self.clock
            .iter_mut()
            .try_for_each(|clock| clock.sync(stream))
    }
}

/// El chip y el tamaño de la RAM también los decide la ROM.
impl State for Cartridge {
    fn sync(&mut self, stream: &mut Stream<'_>) -> Result<(), StateError> {
        self.ram.as_mut_slice().sync(stream)?;
        match &mut self.mapper {
            Mapper::None => Ok(()),
            Mapper::Mbc1(mbc) => mbc.sync(stream),
            Mapper::Mbc2(mbc) => mbc.sync(stream),
            Mapper::Mbc3(mbc) => mbc.sync(stream),
            Mapper::Mbc5(mbc) => mbc.sync(stream),
        }
    }
}
