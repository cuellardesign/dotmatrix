use crate::{Button, GameBoy};
use std::collections::VecDeque;

/// Imágenes entre una copia del estado y la siguiente.
const INTERVAL: usize = 10;

/// Una copia de la consola y los botones de las imágenes que vinieron después.
struct Stretch {
    state: Vec<u8>,
    frames: Vec<Vec<Button>>,
}

/// Historia reciente de la partida. Para volver atrás se carga la copia más
/// cercana y se repite lo que se jugó desde ella.
pub struct Rewind {
    stretches: VecDeque<Stretch>,
    bytes: usize,
    limit: usize,
    is_cut: bool,
}

impl Rewind {
    /// `limit` es la memoria máxima de las copias, en bytes.
    pub fn new(limit: usize) -> Self {
        Self {
            stretches: VecDeque::new(),
            bytes: 0,
            limit,
            is_cut: false,
        }
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Hay que llamarla justo antes de cada `run_frame`, con los botones pulsados.
    pub fn record(&mut self, game: &GameBoy, buttons: &[Button]) {
        let needs_copy = self
            .stretches
            .back()
            .is_none_or(|last| last.frames.len() >= INTERVAL);
        if needs_copy || std::mem::take(&mut self.is_cut) {
            self.is_cut = false;
            let state = game.save_state();
            self.bytes += state.len();
            self.stretches.push_back(Stretch {
                state,
                frames: Vec::with_capacity(INTERVAL),
            });
            while self.bytes > self.limit
                && let Some(oldest) = self.stretches.pop_front()
            {
                self.bytes -= oldest.state.len();
            }
        }
        if let Some(last) = self.stretches.back_mut() {
            last.frames.push(buttons.to_vec());
        }
    }

    /// Avisa de que la consola se ha movido sin pasar por `record`: paso a paso
    /// o al cargar un estado.
    pub fn cut(&mut self) {
        self.is_cut = true;
    }

    /// Vuelve una imagen atrás. Devuelve `false` si no queda historia.
    pub fn back(&mut self, game: &mut GameBoy) -> bool {
        let Some(last) = self.stretches.back_mut() else {
            return false;
        };
        last.frames.pop();
        if game.load_state(&last.state).is_err() {
            return false;
        }
        for buttons in &last.frames {
            for button in Button::ALL {
                game.set_button(button, buttons.contains(&button));
            }
            game.run_frame();
        }
        if last.frames.is_empty() {
            self.bytes -= last.state.len();
            self.stretches.pop_back();
        }
        true
    }
}
