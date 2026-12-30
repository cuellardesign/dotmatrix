use super::{Registers, Sprite, lcdc};
use crate::SCREEN_WIDTH;
use crate::state::state;

/// Puntos que pasan antes de que empiece a salir nada.
const WARM_UP_DOTS: u8 = 4;
/// Lo que tarda en leerse una tesela: 2 puntos por el número y 2 por cada mitad.
const FETCH_DOTS: u8 = 6;
/// Un sprite espera a que la lectura del fondo llegue hasta aquí.
const SPRITE_WAITS_UNTIL: u8 = 5;
const TILE_WIDTH: u8 = 8;

mod attribute {
    pub const PALETTE: u8 = 0x10;
    pub const FLIP_X: u8 = 0x20;
    pub const FLIP_Y: u8 = 0x40;
    pub const BEHIND: u8 = 0x80;
}

#[derive(Clone, Copy, Default)]
struct SpritePixel {
    /// 0 es transparente.
    color: u8,
    attributes: u8,
}

/// Una línea a medio dibujar. El fondo se lee tesela a tesela mientras los
/// píxeles van saliendo de uno en uno; los sprites y la ventana lo detienen.
#[derive(Clone)]
pub struct Drawing {
    running: bool,
    warm_up: u8,
    /// Píxeles que ya han salido, contando los 8 que quedan fuera por la izquierda.
    position: u8,
    /// Píxeles que se tiran para ajustar el desplazamiento fino.
    discard: u8,

    fetch_dot: u8,
    /// Teselas de fondo ya leídas en esta línea.
    fetched_tiles: u8,
    tile: u8,
    low: u8,
    high: u8,
    /// Píxeles de fondo listos, dos bits cada uno, el siguiente arriba del todo.
    background_low: u8,
    background_high: u8,
    background_left: u8,

    sprite_pixels: [SpritePixel; 8],
    /// Un bit por cada sprite de la línea ya mezclado.
    sprites_done: u16,
    /// Puntos que faltan para acabar de leer un sprite.
    sprite_dots: u8,

    /// La línea WY ya ha pasado en esta imagen.
    window_reached: bool,
    in_window: bool,
    /// Fila de la ventana, que solo avanza en las líneas donde se ha visto.
    window_row: u8,
}

impl Drawing {
    pub fn new() -> Self {
        Self {
            running: false,
            warm_up: 0,
            position: 0,
            discard: 0,
            fetch_dot: 0,
            fetched_tiles: 0,
            tile: 0,
            low: 0,
            high: 0,
            background_low: 0,
            background_high: 0,
            background_left: 0,
            sprite_pixels: [SpritePixel::default(); 8],
            sprites_done: 0,
            sprite_dots: 0,
            window_reached: false,
            in_window: false,
            window_row: 0,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn reach_window(&mut self) {
        self.window_reached = true;
    }

    pub fn finish_frame(&mut self) {
        self.window_reached = false;
        self.in_window = false;
        self.window_row = 0;
    }

    pub fn start_line(&mut self) {
        *self = Self {
            running: true,
            warm_up: WARM_UP_DOTS,
            window_reached: self.window_reached,
            window_row: self.window_row,
            ..Self::new()
        };
    }

    /// Avanza un punto de reloj.
    pub fn step(
        &mut self,
        line: u8,
        registers: &Registers,
        video_ram: &[u8; 0x2000],
        sprites: &[Sprite],
        output: &mut [u8],
    ) {
        if self.warm_up > 0 {
            self.warm_up -= 1;
            if self.warm_up == 0 {
                // La primera tesela sale fuera de la pantalla y no se ve.
                self.background_left = TILE_WIDTH;
                self.discard = registers.scroll_x % TILE_WIDTH;
            }
            return;
        }
        self.enter_window(registers);
        if self.background_left == 0 && self.fetch_dot == FETCH_DOTS {
            self.background_low = self.low;
            self.background_high = self.high;
            self.background_left = TILE_WIDTH;
            self.fetched_tiles += 1;
            self.fetch_dot = 0;
        }
        if self.fetch_sprite(line, registers, video_ram, sprites) {
            return;
        }
        if self.background_left > 0 {
            self.shift_out(registers, output);
        }
        self.fetch_background(line, registers, video_ram);
    }

    fn enter_window(&mut self, registers: &Registers) {
        // WX se guarda con 7 de más y `position` cuenta con 8 de más.
        if !self.in_window
            && self.window_reached
            && registers.has(lcdc::WINDOW)
            && self.discard == 0
            && self.position == registers.window_x.saturating_add(1)
        {
            self.in_window = true;
            self.background_left = 0;
            self.fetch_dot = 0;
            self.fetched_tiles = 0;
        }
    }

    /// Devuelve si hay un sprite deteniendo la salida de píxeles.
    fn fetch_sprite(
        &mut self,
        line: u8,
        registers: &Registers,
        video_ram: &[u8; 0x2000],
        sprites: &[Sprite],
    ) -> bool {
        if self.discard > 0 || !registers.has(lcdc::SPRITES) {
            return false;
        }
        let next = sprites.iter().enumerate().find(|(index, sprite)| {
            sprite.x == self.position && self.sprites_done & (1 << index) == 0
        });
        let Some((index, sprite)) = next else {
            return false;
        };
        if self.sprite_dots == 0 {
            if self.fetch_dot < SPRITE_WAITS_UNTIL {
                self.fetch_background(line, registers, video_ram);
                return true;
            }
            self.sprite_dots = FETCH_DOTS;
        }
        self.sprite_dots -= 1;
        if self.sprite_dots == 0 {
            self.sprites_done |= 1 << index;
            self.mix_sprite(line, sprite, registers, video_ram);
        }
        true
    }

    /// Añade un sprite a la cola: los que ya estaban tienen preferencia.
    fn mix_sprite(
        &mut self,
        line: u8,
        sprite: &Sprite,
        registers: &Registers,
        video_ram: &[u8; 0x2000],
    ) {
        let height = if registers.has(lcdc::TALL_SPRITES) {
            16
        } else {
            8
        };
        let mut row = (line + 16).wrapping_sub(sprite.y) & (height - 1);
        if sprite.attributes & attribute::FLIP_Y != 0 {
            row = height - 1 - row;
        }
        let tile = if height == 16 {
            sprite.tile & 0xFE
        } else {
            sprite.tile
        };
        let address = usize::from(tile) * 16 + usize::from(row) * 2;
        let (low, high) = (video_ram[address], video_ram[address + 1]);
        for (column, slot) in self.sprite_pixels.iter_mut().enumerate() {
            let bit = if sprite.attributes & attribute::FLIP_X != 0 {
                column
            } else {
                7 - column
            };
            let color = (low >> bit & 1) | (high >> bit & 1) << 1;
            if slot.color == 0 {
                *slot = SpritePixel {
                    color,
                    attributes: sprite.attributes,
                };
            }
        }
    }

    fn fetch_background(&mut self, line: u8, registers: &Registers, video_ram: &[u8; 0x2000]) {
        if self.fetch_dot == FETCH_DOTS {
            return;
        }
        self.fetch_dot += 1;
        let row = if self.in_window {
            self.window_row
        } else {
            line.wrapping_add(registers.scroll_y)
        };
        match self.fetch_dot {
            2 => {
                let (map_bit, column) = if self.in_window {
                    (lcdc::WINDOW_MAP, self.fetched_tiles)
                } else {
                    let scrolled = registers.scroll_x / 8 + self.fetched_tiles;
                    (lcdc::BACKGROUND_MAP, scrolled % 32)
                };
                let map = if registers.has(map_bit) {
                    0x1C00
                } else {
                    0x1800
                };
                self.tile = video_ram[map + usize::from(row / 8) * 32 + usize::from(column)];
            }
            4 => self.low = video_ram[tile_row(self.tile, row, registers)],
            6 => self.high = video_ram[tile_row(self.tile, row, registers) + 1],
            _ => {}
        }
    }

    /// Saca un píxel; los 8 primeros caen fuera de la pantalla.
    fn shift_out(&mut self, registers: &Registers, output: &mut [u8]) {
        let background = self.background_low >> 7 | (self.background_high >> 7) << 1;
        self.background_low <<= 1;
        self.background_high <<= 1;
        self.background_left -= 1;
        if self.discard > 0 {
            self.discard -= 1;
            return;
        }
        let sprite = self.sprite_pixels[0];
        self.sprite_pixels.rotate_left(1);
        self.sprite_pixels[7] = SpritePixel::default();

        if self.position >= TILE_WIDTH {
            output[usize::from(self.position - TILE_WIDTH)] = shade(background, sprite, registers);
        }
        self.position += 1;
        if usize::from(self.position - 1) == SCREEN_WIDTH + usize::from(TILE_WIDTH) - 1 {
            self.running = false;
            self.window_row += u8::from(self.in_window);
        }
    }
}

/// Dónde está una fila de una tesela de fondo.
fn tile_row(tile: u8, row: u8, registers: &Registers) -> usize {
    let start = if registers.has(lcdc::LOW_TILES) {
        usize::from(tile) * 16
    } else {
        // Aquí el número de tesela lleva signo, alrededor de la 256.
        0x1000_usize.wrapping_add_signed(isize::from(tile as i8) * 16)
    };
    start + usize::from(row % 8) * 2
}

/// Decide qué se ve, sprite o fondo, y le aplica su paleta.
fn shade(background: u8, sprite: SpritePixel, registers: &Registers) -> u8 {
    let background = if registers.has(lcdc::BACKGROUND) {
        background
    } else {
        0
    };
    let hidden = sprite.attributes & attribute::BEHIND != 0 && background != 0;
    let (color, palette) = if sprite.color != 0 && registers.has(lcdc::SPRITES) && !hidden {
        let second = sprite.attributes & attribute::PALETTE != 0;
        (sprite.color, registers.sprite_palettes[usize::from(second)])
    } else {
        (background, registers.background_palette)
    };
    palette >> (color * 2) & 3
}

state!(struct SpritePixel { color, attributes });

state!(struct Drawing { running, warm_up, position, discard, fetch_dot, fetched_tiles, tile, low, high, background_low, background_high, background_left, sprite_pixels, sprites_done, sprite_dots, window_reached, in_window, window_row });
