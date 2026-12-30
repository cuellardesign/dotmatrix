use crate::state::state;
/// Bytes que ocupa la tabla de sprites.
const LENGTH: u8 = 0xA0;

/// Copia de 160 bytes a la tabla de sprites, uno por ciclo de máquina. Empieza
/// dos ciclos después de pedirla y, mientras dura, el procesador no ve la tabla.
#[derive(Clone)]
pub struct Dma {
    register: u8,
    /// Ciclos que faltan para que arranque la última petición.
    start_delay: u8,
    /// Siguiente byte de la copia en curso.
    next: Option<u8>,
}

/// Un byte por copiar: de qué dirección y a qué posición de la tabla.
pub struct Transfer {
    pub source: u16,
    pub index: u8,
}

impl Dma {
    pub fn new() -> Self {
        Self {
            register: 0xFF,
            start_delay: 0,
            next: None,
        }
    }

    pub fn read(&self) -> u8 {
        self.register
    }

    /// Una petición nueva no corta la copia en curso hasta que arranca.
    pub fn write(&mut self, value: u8) {
        self.register = value;
        self.start_delay = 2;
    }

    pub fn is_active(&self) -> bool {
        self.next.is_some()
    }

    /// Avanza un ciclo de máquina.
    pub fn tick(&mut self) -> Option<Transfer> {
        self.next = self
            .next
            .map(|index| index + 1)
            .filter(|&index| index < LENGTH);
        if self.start_delay > 0 {
            self.start_delay -= 1;
            if self.start_delay == 0 {
                self.next = Some(0);
            }
        }
        let index = self.next?;
        // Por encima de E000 no hay nada nuevo: se repite la memoria de trabajo.
        let page = match self.register {
            0xE0..=0xFF => self.register - 0x20,
            page => page,
        };
        Some(Transfer {
            source: u16::from_be_bytes([page, index]),
            index,
        })
    }
}

state!(struct Dma { register, start_delay, next });
