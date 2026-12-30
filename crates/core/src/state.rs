//! Estados guardados: toda la consola en unos bytes, menos la ROM.
//!
//! Cada pieza enumera sus campos una sola vez, con `state!`, y esa lista vale
//! para escribir y para leer. Si se añade un campo y no se pone, no compila.

use std::fmt;

/// Hay que subirla cada vez que cambie algún campo de la consola.
const VERSION: u16 = 1;
const MAGIC: [u8; 4] = *b"DMTX";
const CHECKSUM_SIZE: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateError {
    /// El archivo es otra cosa.
    NotAState,
    /// Lo guardó otra versión de Dotmatrix.
    WrongVersion(u16),
    /// Es de otra ROM.
    OtherGame,
    /// Está cortado o alterado.
    Damaged,
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAState => write!(f, "no es un estado guardado de Dotmatrix"),
            Self::WrongVersion(found) => write!(
                f,
                "lo guardó otra versión de Dotmatrix (formato {found}; esta usa el {VERSION})"
            ),
            Self::OtherGame => write!(f, "es de otro juego"),
            Self::Damaged => write!(f, "el archivo está dañado"),
        }
    }
}

impl std::error::Error for StateError {}

/// Recorre los campos en un sentido o en el otro.
pub enum Stream<'a> {
    Save(&'a mut Vec<u8>),
    Load(&'a [u8]),
}

impl Stream<'_> {
    fn bytes(&mut self, bytes: &mut [u8]) -> Result<(), StateError> {
        match self {
            Self::Save(output) => output.extend_from_slice(bytes),
            Self::Load(input) => {
                let (head, rest) = input
                    .split_at_checked(bytes.len())
                    .ok_or(StateError::Damaged)?;
                bytes.copy_from_slice(head);
                *input = rest;
            }
        }
        Ok(())
    }
}

pub trait State {
    /// Escribe el valor o lo sustituye por el leído.
    fn sync(&mut self, stream: &mut Stream<'_>) -> Result<(), StateError>;
}

/// Escribe `machine`, precedida de la huella de su ROM.
pub fn save(machine: &mut impl State, rom_id: u64) -> Vec<u8> {
    let mut output = Vec::new();
    output.extend(MAGIC);
    output.extend(VERSION.to_le_bytes());
    output.extend(rom_id.to_le_bytes());
    machine
        .sync(&mut Stream::Save(&mut output))
        .expect("escribir en memoria no falla");
    output.extend(fingerprint(&output).to_le_bytes());
    output
}

/// Rellena `machine`. Si da error puede quedar a medias: hay que descartarla.
pub fn load(machine: &mut impl State, rom_id: u64, bytes: &[u8]) -> Result<(), StateError> {
    let rest = bytes.strip_prefix(&MAGIC).ok_or(StateError::NotAState)?;
    let (version, rest) = rest.split_first_chunk().ok_or(StateError::Damaged)?;
    match u16::from_le_bytes(*version) {
        VERSION => {}
        other => return Err(StateError::WrongVersion(other)),
    }
    let (id, rest) = rest.split_first_chunk().ok_or(StateError::Damaged)?;
    let (body, checksum) = rest
        .split_last_chunk::<CHECKSUM_SIZE>()
        .ok_or(StateError::Damaged)?;
    if fingerprint(&bytes[..bytes.len() - CHECKSUM_SIZE]) != u64::from_le_bytes(*checksum) {
        return Err(StateError::Damaged);
    }
    if u64::from_le_bytes(*id) != rom_id {
        return Err(StateError::OtherGame);
    }
    let mut stream = Stream::Load(body);
    machine.sync(&mut stream)?;
    match stream {
        Stream::Load([]) => Ok(()),
        _ => Err(StateError::Damaged),
    }
}

/// Huella FNV-1a: descubre archivos dañados, no protege de quien quiera engañar.
pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

macro_rules! numbers {
    ($($number:ty),+) => {
        $(impl State for $number {
            fn sync(&mut self, stream: &mut Stream<'_>) -> Result<(), StateError> {
                let mut bytes = self.to_le_bytes();
                stream.bytes(&mut bytes)?;
                *self = Self::from_le_bytes(bytes);
                Ok(())
            }
        })+
    };
}

numbers!(u8, u16, u32, u64, i16);

impl State for bool {
    fn sync(&mut self, stream: &mut Stream<'_>) -> Result<(), StateError> {
        let mut byte = u8::from(*self);
        byte.sync(stream)?;
        *self = match byte {
            0 => false,
            1 => true,
            _ => return Err(StateError::Damaged),
        };
        Ok(())
    }
}

impl<T: State> State for [T] {
    fn sync(&mut self, stream: &mut Stream<'_>) -> Result<(), StateError> {
        self.iter_mut().try_for_each(|item| item.sync(stream))
    }
}

impl<T: State, const N: usize> State for [T; N] {
    fn sync(&mut self, stream: &mut Stream<'_>) -> Result<(), StateError> {
        self.as_mut_slice().sync(stream)
    }
}

impl<T: State + ?Sized> State for Box<T> {
    fn sync(&mut self, stream: &mut Stream<'_>) -> Result<(), StateError> {
        (**self).sync(stream)
    }
}

impl<T: State + Default> State for Option<T> {
    fn sync(&mut self, stream: &mut Stream<'_>) -> Result<(), StateError> {
        let mut present = self.is_some();
        present.sync(stream)?;
        if !present {
            *self = None;
            return Ok(());
        }
        self.get_or_insert_default().sync(stream)
    }
}

/// Para listas cortas, de menos de 256.
impl<T: State + Default + Clone> State for Vec<T> {
    fn sync(&mut self, stream: &mut Stream<'_>) -> Result<(), StateError> {
        let mut length = self.len() as u8;
        length.sync(stream)?;
        self.resize(usize::from(length), T::default());
        self.as_mut_slice().sync(stream)
    }
}

/// Enumera lo que se guarda de una estructura o los valores de una enumeración.
macro_rules! state {
    (struct $name:ident { $($field:ident),* $(,)? } $(skip { $($skipped:ident),* })?) => {
        impl $crate::state::State for $name {
            fn sync(
                &mut self,
                stream: &mut $crate::state::Stream<'_>,
            ) -> Result<(), $crate::state::StateError> {
                let Self { $($field,)* $($($skipped: _,)*)? } = self;
                $($crate::state::State::sync($field, stream)?;)*
                Ok(())
            }
        }
    };
    (enum $name:ident { $($value:ident),* $(,)? }) => {
        impl $crate::state::State for $name {
            fn sync(
                &mut self,
                stream: &mut $crate::state::Stream<'_>,
            ) -> Result<(), $crate::state::StateError> {
                let mut code = *self as u8;
                $crate::state::State::sync(&mut code, stream)?;
                *self = [$(Self::$value),*]
                    .into_iter()
                    .find(|value| *value as u8 == code)
                    .ok_or($crate::state::StateError::Damaged)?;
                Ok(())
            }
        }
    };
}

pub(crate) use state;
