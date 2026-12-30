use std::collections::VecDeque;

/// Sonido que se tiene de reserva, en segundos: lo que se tarda en oír lo que pasa.
const MARGIN: f64 = 0.05;
/// Cuánto se puede estirar o encoger el sonido para mantener la reserva. Medio
/// por ciento no se nota al oído.
const MAX_ADJUST: f64 = 0.005;
/// Lo que puede cambiar el volumen por muestra, para que no chasquee.
const FADE: f32 = 0.002;
/// Lo que queda del último valor en cada muestra cuando se acaba el sonido.
const DECAY: f32 = 0.99;

/// Cola entre el juego, que produce sonido por imágenes, y la tarjeta, que lo
/// pide a su propio ritmo.
pub struct SoundBuffer {
    queue: VecDeque<[f32; 2]>,
    /// Reserva que se intenta mantener, en muestras.
    target: usize,
    playing: bool,
    last: [f32; 2],
    volume: f32,
    muted: bool,
}

impl SoundBuffer {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            queue: VecDeque::new(),
            target: (f64::from(sample_rate) * MARGIN) as usize,
            playing: false,
            last: [0.0; 2],
            volume: 1.0,
            muted: false,
        }
    }

    pub fn push(&mut self, samples: &[[f32; 2]]) {
        // Si la tarjeta deja de pedir, no se acumula sin fin.
        let room = (8 * self.target).saturating_sub(self.queue.len());
        self.queue.extend(samples.iter().take(room));
    }

    pub fn queued(&self) -> usize {
        self.queue.len()
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    /// A qué velocidad hay que convertir lo siguiente: algo más de 1 si sobra
    /// reserva y algo menos si falta.
    pub fn speed(&self) -> f64 {
        let excess = self.queue.len() as f64 / self.target as f64 - 1.0;
        1.0 + excess.clamp(-1.0, 1.0) * MAX_ADJUST
    }

    /// Rellena lo que pide la tarjeta, con `channels` altavoces.
    pub fn fill(&mut self, output: &mut [f32], channels: usize) {
        // Hay tarjetas que piden mucho de golpe: la reserva tiene que cubrirlo.
        self.target = self.target.max(2 * output.len() / channels.max(1));
        self.playing |= self.queue.len() >= self.target;
        for speakers in output.chunks_mut(channels.max(1)) {
            let next = self.queue.front().copied().filter(|_| self.playing);
            self.last = match next {
                Some(sample) => {
                    self.queue.pop_front();
                    sample
                }
                None => {
                    self.playing = false;
                    self.last.map(|side| side * DECAY)
                }
            };
            let goal = if self.muted { 0.0 } else { 1.0 };
            self.volume += (goal - self.volume).clamp(-FADE, FADE);
            let [left, right] = self.last.map(|side| side * self.volume);
            speakers.fill(0.0);
            match speakers {
                [] => {}
                [single] => *single = (left + right) / 2.0,
                [first, second, ..] => (*first, *second) = (left, right),
            }
        }
    }
}
