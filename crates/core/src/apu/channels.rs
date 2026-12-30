//! Los cuatro canales y las piezas que comparten.

use crate::state::state;
/// Bits de los registros NRx4.
const TRIGGER: u8 = 0x80;
const LENGTH_ENABLE: u8 = 0x40;

/// Apaga el canal al cabo de un rato, si se le pide.
#[derive(Clone)]
pub struct Length {
    left: u16,
    enabled: bool,
}

impl Length {
    fn new() -> Self {
        Self {
            left: 0,
            enabled: false,
        }
    }

    /// Avanza un paso y dice si se ha acabado el tiempo.
    fn tick(&mut self) -> bool {
        if !self.enabled || self.left == 0 {
            return false;
        }
        self.left -= 1;
        self.left == 0
    }

    /// Escritura en NRx4. `idle_next` indica que el próximo paso del secuenciador
    /// no cuenta duración: entonces, activarla ya descuenta uno. Dice si el canal
    /// se apaga por eso.
    fn control(&mut self, value: u8, full: u16, idle_next: bool) -> bool {
        let was_enabled = self.enabled;
        self.enabled = value & LENGTH_ENABLE != 0;
        let expired = idle_next && !was_enabled && self.tick();
        if value & TRIGGER == 0 {
            return expired;
        }
        if self.left == 0 {
            self.left = full;
            if idle_next {
                self.tick();
            }
        }
        false
    }
}

/// Volumen que sube o baja solo.
#[derive(Clone)]
pub struct Envelope {
    register: u8,
    volume: u8,
    timer: u8,
}

impl Envelope {
    fn new(register: u8) -> Self {
        Self {
            register,
            volume: 0,
            timer: 0,
        }
    }

    /// El conversor a voltaje se apaga si no hay ni volumen ni subida.
    fn dac_on(&self) -> bool {
        self.register & 0xF8 != 0
    }

    fn trigger(&mut self) {
        self.volume = self.register >> 4;
        self.timer = self.period();
    }

    fn period(&self) -> u8 {
        match self.register & 0x07 {
            0 => 8,
            period => period,
        }
    }

    fn tick(&mut self) {
        self.timer = self.timer.saturating_sub(1);
        if self.timer > 0 {
            return;
        }
        self.timer = self.period();
        if self.register & 0x07 != 0 {
            let rises = self.register & 0x08 != 0;
            self.volume = match self.volume {
                0..=14 if rises => self.volume + 1,
                1..=15 if !rises => self.volume - 1,
                volume => volume,
            };
        }
    }
}

/// Los canales 1 y 2 repiten ocho pasos altos o bajos.
const DUTIES: [u8; 4] = [0b1000_0000, 0b1000_0001, 0b1110_0001, 0b0111_1110];
const SHORT_LENGTH: u16 = 64;

/// Onda cuadrada.
#[derive(Clone)]
pub struct Pulse {
    pub on: bool,
    pub frequency: u16,
    duty: u8,
    step: u8,
    /// Ciclos de máquina hasta el siguiente paso.
    timer: u16,
    length: Length,
    envelope: Envelope,
}

impl Pulse {
    pub fn new() -> Self {
        Self {
            on: false,
            frequency: 0,
            duty: 0,
            step: 0,
            timer: 0,
            length: Length::new(),
            envelope: Envelope::new(0),
        }
    }

    /// Como lo deja el pitido del arranque: encendido, pero ya sin volumen.
    pub fn after_boot() -> Self {
        Self {
            on: true,
            frequency: 0x7C1,
            duty: 2,
            envelope: Envelope::new(0xF3),
            ..Self::new()
        }
    }

    /// Sin corriente se pierde todo menos la duración.
    pub fn power_off(&mut self) {
        *self = Self {
            length: Length {
                enabled: false,
                ..self.length.clone()
            },
            ..Self::new()
        };
    }

    pub fn write_length(&mut self, value: u8) {
        self.length.left = SHORT_LENGTH - u16::from(value & 0x3F);
    }

    pub fn write_duty(&mut self, value: u8) {
        self.duty = value >> 6;
    }

    pub fn write_envelope(&mut self, value: u8) {
        self.envelope.register = value;
        self.on &= self.envelope.dac_on();
    }

    pub fn write_frequency_low(&mut self, value: u8) {
        self.frequency = self.frequency & 0x700 | u16::from(value);
    }

    /// Dice si la escritura ha disparado la nota.
    pub fn write_control(&mut self, value: u8, idle_next: bool) -> bool {
        self.frequency = self.frequency & 0x0FF | u16::from(value & 0x07) << 8;
        if self.length.control(value, SHORT_LENGTH, idle_next) {
            self.on = false;
        }
        let trigger = value & TRIGGER != 0;
        if trigger {
            self.on = self.envelope.dac_on();
            self.timer = self.period();
            self.envelope.trigger();
        }
        trigger
    }

    fn period(&self) -> u16 {
        2048 - self.frequency
    }

    /// Avanza un ciclo de máquina.
    pub fn tick(&mut self) {
        if !self.on {
            return;
        }
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            self.timer = self.period();
            self.step = (self.step + 1) & 7;
        }
    }

    pub fn tick_length(&mut self) {
        if self.length.tick() {
            self.on = false;
        }
    }

    pub fn tick_envelope(&mut self) {
        self.envelope.tick();
    }

    pub fn level(&self) -> i16 {
        let high = DUTIES[usize::from(self.duty & 3)] >> (self.step & 7) & 1;
        analog(self.envelope.dac_on(), self.on, high * self.envelope.volume)
    }
}

/// Barrido del canal 1: cambia la nota sola, hacia arriba o hacia abajo.
#[derive(Clone)]
pub struct Sweep {
    register: u8,
    /// Copia de la frecuencia con la que hace las cuentas.
    shadow: u16,
    timer: u8,
    enabled: bool,
    /// Ya ha restado alguna vez desde el último disparo.
    has_subtracted: bool,
}

impl Sweep {
    const SUBTRACT: u8 = 0x08;
    const MAX_FREQUENCY: u16 = 2047;

    pub fn new(register: u8) -> Self {
        Self {
            register,
            shadow: 0,
            timer: 0,
            enabled: false,
            has_subtracted: false,
        }
    }

    fn pace(&self) -> u8 {
        self.register >> 4 & 0x07
    }

    fn shift(&self) -> u8 {
        self.register & 0x07
    }

    fn reload(&mut self) {
        self.timer = match self.pace() {
            0 => 8,
            pace => pace,
        };
    }

    pub fn write(&mut self, value: u8, channel: &mut Pulse) {
        // Dejar de restar después de haber restado apaga el canal.
        if self.has_subtracted && value & Self::SUBTRACT == 0 {
            channel.on = false;
        }
        self.register = value;
    }

    pub fn trigger(&mut self, channel: &mut Pulse) {
        self.shadow = channel.frequency;
        self.has_subtracted = false;
        self.reload();
        self.enabled = self.pace() != 0 || self.shift() != 0;
        if self.shift() != 0 {
            self.next_frequency(channel);
        }
    }

    /// Calcula la siguiente frecuencia; si se sale, apaga el canal.
    fn next_frequency(&mut self, channel: &mut Pulse) -> Option<u16> {
        let change = self.shadow >> self.shift();
        let next = if self.register & Self::SUBTRACT != 0 {
            self.has_subtracted = true;
            self.shadow.saturating_sub(change)
        } else {
            self.shadow.saturating_add(change)
        };
        if next > Self::MAX_FREQUENCY {
            channel.on = false;
            return None;
        }
        Some(next)
    }

    pub fn tick(&mut self, channel: &mut Pulse) {
        self.timer = self.timer.saturating_sub(1);
        if self.timer > 0 {
            return;
        }
        self.reload();
        if !self.enabled || self.pace() == 0 {
            return;
        }
        if let Some(next) = self.next_frequency(channel)
            && self.shift() != 0
        {
            self.shadow = next;
            channel.frequency = next;
            self.next_frequency(channel);
        }
    }
}

const LONG_LENGTH: u16 = 256;

/// Canal 3: repite una onda de 32 muestras que escribe el juego.
#[derive(Clone)]
pub struct Wave {
    pub on: bool,
    pub ram: [u8; 16],
    dac_on: bool,
    volume: u8,
    frequency: u16,
    position: u8,
    /// Último byte leído, que es lo que suena.
    buffer: u8,
    /// Medios ciclos de máquina hasta la siguiente lectura.
    timer: u16,
    /// Acaba de leer: solo en ese instante puede el procesador ver la memoria.
    just_read: bool,
    length: Length,
}

impl Wave {
    /// Lo que tarda de más en arrancar, en medios ciclos de máquina.
    const START_DELAY: u16 = 3;

    pub fn new() -> Self {
        Self {
            on: false,
            ram: [0; 16],
            dac_on: false,
            volume: 0,
            frequency: 0,
            position: 0,
            buffer: 0,
            timer: 0,
            just_read: false,
            length: Length::new(),
        }
    }

    /// Sin corriente se conservan la onda y la duración.
    pub fn power_off(&mut self) {
        *self = Self {
            ram: self.ram,
            length: Length {
                enabled: false,
                ..self.length.clone()
            },
            ..Self::new()
        };
    }

    /// Posición de la memoria que ve el procesador. Con el canal sonando, solo
    /// la que se está leyendo, y solo en el momento justo.
    fn visible(&self, index: usize) -> Option<usize> {
        match (self.on, self.just_read) {
            (false, _) => Some(index),
            (true, true) => Some(usize::from(self.position / 2)),
            (true, false) => None,
        }
    }

    pub fn read_ram(&self, index: usize) -> u8 {
        self.visible(index).map_or(0xFF, |index| self.ram[index])
    }

    pub fn write_ram(&mut self, index: usize, value: u8) {
        if let Some(index) = self.visible(index) {
            self.ram[index] = value;
        }
    }

    pub fn write_dac(&mut self, value: u8) {
        self.dac_on = value & 0x80 != 0;
        self.on &= self.dac_on;
    }

    pub fn write_length(&mut self, value: u8) {
        self.length.left = LONG_LENGTH - u16::from(value);
    }

    pub fn write_volume(&mut self, value: u8) {
        self.volume = value >> 5 & 0x03;
    }

    pub fn write_frequency_low(&mut self, value: u8) {
        self.frequency = self.frequency & 0x700 | u16::from(value);
    }

    pub fn write_control(&mut self, value: u8, idle_next: bool) {
        self.frequency = self.frequency & 0x0FF | u16::from(value & 0x07) << 8;
        if self.length.control(value, LONG_LENGTH, idle_next) {
            self.on = false;
        }
        if value & TRIGGER != 0 {
            if self.on && self.timer == 1 {
                self.corrupt();
            }
            self.on = self.dac_on;
            self.position = 0;
            self.timer = self.period() + Self::START_DELAY;
        }
    }

    /// Fallo del chip original: volver a disparar justo cuando va a leer
    /// estropea el principio de la onda.
    fn corrupt(&mut self) {
        let index = usize::from((self.position + 1) % 32 / 2);
        if index < 4 {
            self.ram[0] = self.ram[index];
        } else {
            let start = index / 4 * 4;
            self.ram.copy_within(start..start + 4, 0);
        }
    }

    fn period(&self) -> u16 {
        2048 - self.frequency
    }

    /// Avanza un ciclo de máquina.
    pub fn tick(&mut self) {
        self.just_read = false;
        if !self.on {
            return;
        }
        for _ in 0..2 {
            self.just_read = false;
            self.timer = self.timer.saturating_sub(1);
            if self.timer == 0 {
                self.timer = self.period();
                self.position = (self.position + 1) % 32;
                self.buffer = self.ram[usize::from(self.position / 2)];
                self.just_read = true;
            }
        }
    }

    pub fn tick_length(&mut self) {
        if self.length.tick() {
            self.on = false;
        }
    }

    pub fn level(&self) -> i16 {
        let sample = if self.position.is_multiple_of(2) {
            self.buffer >> 4
        } else {
            self.buffer & 0x0F
        };
        let sample = match self.volume {
            0 => 0,
            volume => sample >> (volume - 1),
        };
        analog(self.dac_on, self.on, sample)
    }
}

/// Canal 4: ruido, sacado de un registro que se va mezclando consigo mismo.
#[derive(Clone)]
pub struct Noise {
    pub on: bool,
    register: u8,
    shifter: u16,
    /// Ciclos de máquina hasta el siguiente paso.
    timer: u32,
    length: Length,
    envelope: Envelope,
}

impl Noise {
    pub fn new() -> Self {
        Self {
            on: false,
            register: 0,
            shifter: 0,
            timer: 0,
            length: Length::new(),
            envelope: Envelope::new(0),
        }
    }

    pub fn power_off(&mut self) {
        *self = Self {
            length: Length {
                enabled: false,
                ..self.length.clone()
            },
            ..Self::new()
        };
    }

    pub fn write_length(&mut self, value: u8) {
        self.length.left = SHORT_LENGTH - u16::from(value & 0x3F);
    }

    pub fn write_envelope(&mut self, value: u8) {
        self.envelope.register = value;
        self.on &= self.envelope.dac_on();
    }

    pub fn write_frequency(&mut self, value: u8) {
        self.register = value;
    }

    pub fn write_control(&mut self, value: u8, idle_next: bool) {
        if self.length.control(value, SHORT_LENGTH, idle_next) {
            self.on = false;
        }
        if value & TRIGGER != 0 {
            self.on = self.envelope.dac_on();
            self.shifter = 0x7FFF;
            self.timer = self.period();
            self.envelope.trigger();
        }
    }

    fn period(&self) -> u32 {
        let base = match self.register & 0x07 {
            0 => 2,
            divider => 4 * u32::from(divider),
        };
        base << (self.register >> 4)
    }

    /// Avanza un ciclo de máquina.
    pub fn tick(&mut self) {
        const NO_CLOCK_FROM: u8 = 14;
        if !self.on || self.register >> 4 >= NO_CLOCK_FROM {
            return;
        }
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            self.timer = self.period();
            let bit = (self.shifter ^ self.shifter >> 1) & 1;
            self.shifter = self.shifter >> 1 | bit << 14;
            // Modo corto: se repite antes y suena metálico.
            if self.register & 0x08 != 0 {
                self.shifter = self.shifter & !(1 << 6) | bit << 6;
            }
        }
    }

    pub fn tick_length(&mut self) {
        if self.length.tick() {
            self.on = false;
        }
    }

    pub fn tick_envelope(&mut self) {
        self.envelope.tick();
    }

    pub fn level(&self) -> i16 {
        let high = (!self.shifter & 1) as u8;
        analog(self.envelope.dac_on(), self.on, high * self.envelope.volume)
    }
}

/// Pasa de 0..15 a voltaje, de +15 a -15. Con el conversor apagado no sale nada.
fn analog(dac_on: bool, channel_on: bool, digital: u8) -> i16 {
    match (dac_on, channel_on) {
        (false, _) => 0,
        (true, false) => 15,
        (true, true) => 15 - 2 * i16::from(digital),
    }
}

state!(struct Length { left, enabled });

state!(struct Envelope { register, volume, timer });

state!(struct Pulse { on, frequency, duty, step, timer, length, envelope });

state!(struct Sweep { register, shadow, timer, enabled, has_subtracted });

state!(struct Wave { on, ram, dac_on, volume, frequency, position, buffer, timer, just_read, length });

state!(struct Noise { on, register, shifter, timer, length, envelope });
