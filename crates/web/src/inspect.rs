//! Lo que el depurador de la web pregunta a la consola. Solo mira.

use crate::Console;
use dotmatrix_core::{CYCLES_PER_FRAME, SCREEN_HEIGHT, disassemble};
use wasm_bindgen::prelude::wasm_bindgen;

/// Línea que se está dibujando.
const LY: u16 = 0xFF44;
const CYCLES_PER_LINE: u64 = CYCLES_PER_FRAME / 154;

#[wasm_bindgen]
impl Console {
    /// Ejecuta una sola instrucción.
    pub fn step(&mut self) {
        self.game.step();
        self.rewind.cut();
    }

    /// Avanza hasta la línea siguiente; con la pantalla apagada, lo que dura una.
    #[wasm_bindgen(js_name = stepLine)]
    pub fn step_line(&mut self) {
        let line = self.game.peek(LY);
        let end = self.game.cycles() + CYCLES_PER_LINE;
        while self.game.peek(LY) == line && self.game.cycles() < end {
            self.game.step();
        }
        self.rewind.cut();
    }

    /// Dirección en la que hay que parar, o nada.
    #[wasm_bindgen(js_name = setBreakpoint)]
    pub fn set_breakpoint(&mut self, address: Option<u16>) {
        self.breakpoint = address;
    }

    /// Dirección de memoria que para el juego al cambiar, o nada.
    #[wasm_bindgen(js_name = setWatch)]
    pub fn set_watch(&mut self, address: Option<u16>) {
        self.watch = address;
    }

    /// Si la última imagen se ha quedado a medias por una parada.
    #[wasm_bindgen(getter)]
    pub fn stopped(&self) -> bool {
        self.stopped
    }

    /// AF, BC, DE, HL, SP y PC.
    pub fn registers(&self) -> Vec<u16> {
        let r = self.game.registers();
        let pair = |high, low| u16::from_be_bytes([high, low]);
        vec![
            pair(r.a, r.f),
            pair(r.b, r.c),
            pair(r.d, r.e),
            pair(r.h, r.l),
            r.sp,
            r.pc,
        ]
    }

    /// Las próximas `count` instrucciones, como «0150 LD A,B».
    pub fn instructions(&self, count: usize) -> Vec<String> {
        let mut address = self.game.registers().pc;
        (0..count)
            .map(|_| {
                let line = disassemble(|at| self.game.peek(at), address);
                let text = format!("{address:04X} {}", line.text);
                address = address.wrapping_add(line.length);
                text
            })
            .collect()
    }

    /// Los 64 KB que ve el procesador.
    pub fn memory(&self) -> Vec<u8> {
        (0..=u16::MAX)
            .map(|address| self.game.peek(address))
            .collect()
    }

    /// La imagen a medio dibujar.
    pub fn drawing(&self) -> Vec<u8> {
        self.game.drawing().to_vec()
    }

    /// Línea que se dibuja ahora. A partir de la 144 no se dibuja nada.
    #[wasm_bindgen(getter)]
    pub fn line(&self) -> u8 {
        self.game.peek(LY).min(SCREEN_HEIGHT as u8)
    }
}
