//! Puente entre el núcleo y el navegador: solo traduce tipos.

use dotmatrix_core::{Button, GameBoy, Resampler, Rewind};
use wasm_bindgen::prelude::wasm_bindgen;

mod inspect;

/// Memoria para rebobinar: varios minutos en casi todos los juegos.
const REWIND_BYTES: usize = 32 << 20;

/// Una consola con su juego puesto. Los errores llegan a JavaScript como texto.
#[wasm_bindgen]
pub struct Console {
    game: GameBoy,
    resampler: Resampler,
    held: Vec<Button>,
    rewind: Rewind,
    breakpoint: Option<u16>,
    watch: Option<u16>,
    stopped: bool,
}

#[wasm_bindgen]
impl Console {
    #[wasm_bindgen(constructor)]
    pub fn new(rom: Vec<u8>, sample_rate: u32) -> Result<Self, String> {
        Ok(Self {
            game: GameBoy::new(rom).map_err(|error| error.to_string())?,
            resampler: Resampler::new(sample_rate),
            held: Vec::new(),
            rewind: Rewind::new(REWIND_BYTES),
            breakpoint: None,
            watch: None,
            stopped: false,
        })
    }

    /// Identifica el juego, para no mezclar sus partidas con las de otro.
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        format!("{:016x}", self.game.rom_id())
    }

    /// `button` es su puesto en [`Button::ALL`], el mismo que en `web/src/input.ts`.
    #[wasm_bindgen(js_name = setButton)]
    pub fn set_button(&mut self, button: usize, pressed: bool) {
        if let Some(&button) = Button::ALL.get(button) {
            self.held.retain(|&held| held != button);
            if pressed {
                self.held.push(button);
            }
            self.game.set_button(button, pressed);
        }
    }

    /// Avanza una imagen y devuelve su sonido, izquierda y derecha alternadas.
    #[wasm_bindgen(js_name = runFrame)]
    pub fn run_frame(&mut self, speed: f64) -> Vec<f32> {
        self.rewind.record(&self.game, &self.held);
        self.stopped = if self.breakpoint.is_none() && self.watch.is_none() {
            self.game.run_frame();
            false
        } else {
            let (breakpoint, watch) = (self.breakpoint, self.watch);
            let before = watch.map(|address| self.game.peek(address));
            self.game.run_frame_until(|game| {
                Some(game.registers().pc) == breakpoint
                    || watch.map(|address| game.peek(address)) != before
            })
        };
        if self.stopped {
            self.rewind.cut();
        }
        let mut output = Vec::new();
        self.resampler.push(self.game.audio(), speed, &mut output);
        output.into_flattened()
    }

    /// Vuelve una imagen atrás. Devuelve `false` si no queda historia.
    pub fn rewind(&mut self) -> bool {
        let moved = self.rewind.back(&mut self.game);
        // Mandan los botones que se pulsan ahora, no los de entonces.
        for button in Button::ALL {
            self.game.set_button(button, self.held.contains(&button));
        }
        self.rewind.cut();
        moved
    }

    /// Tonos de la pantalla, de 0 (claro) a 3 (oscuro), fila a fila.
    pub fn frame(&self) -> Vec<u8> {
        self.game.frame().to_vec()
    }

    #[wasm_bindgen(js_name = saveState)]
    pub fn save_state(&self) -> Vec<u8> {
        self.game.save_state()
    }

    #[wasm_bindgen(js_name = loadState)]
    pub fn load_state(&mut self, state: &[u8]) -> Result<(), String> {
        self.rewind.cut();
        self.game
            .load_state(state)
            .map_err(|error| error.to_string())
    }

    /// Memoria con pila del cartucho, o nada si no tiene.
    #[wasm_bindgen(js_name = batteryRam)]
    pub fn battery_ram(&self) -> Option<Vec<u8>> {
        self.game.battery_ram().map(<[u8]>::to_vec)
    }

    /// La partida para guardar. `now` va en segundos desde 1970.
    pub fn battery(&self, now: f64) -> Option<Vec<u8>> {
        self.game.battery(now as u64)
    }

    #[wasm_bindgen(js_name = loadBattery)]
    pub fn load_battery(&mut self, saved: &[u8], now: f64) -> Result<(), String> {
        self.game
            .load_battery(saved, now as u64)
            .map_err(|error| error.to_string())
    }
}
