//! Pantalla: recorre 154 líneas de 456 puntos y dibuja las 144 primeras píxel a
//! píxel, para que los cambios a mitad de línea salgan donde deben.

mod drawing;

use crate::interrupts::{Interrupt, Interrupts};
use crate::state::state;
use crate::{SCREEN_HEIGHT, SCREEN_WIDTH};
use drawing::Drawing;

const DOTS_PER_LINE: u16 = 456;
const LAST_LINE: u8 = 153;
const VBLANK_LINE: u8 = 144;
/// Puntos entre el último píxel y la interrupción de fin de línea.
const HBLANK_INTERRUPT_DELAY: u16 = 4;
const PIXELS: usize = SCREEN_WIDTH * SCREEN_HEIGHT;

/// Bits de LCDC.
mod lcdc {
    pub const BACKGROUND: u8 = 0x01;
    pub const SPRITES: u8 = 0x02;
    pub const TALL_SPRITES: u8 = 0x04;
    pub const BACKGROUND_MAP: u8 = 0x08;
    pub const LOW_TILES: u8 = 0x10;
    pub const WINDOW: u8 = 0x20;
    pub const WINDOW_MAP: u8 = 0x40;
    pub const LCD_ON: u8 = 0x80;
}

/// Motivos de interrupción que se eligen en STAT.
mod stat {
    pub const HBLANK: u8 = 0x08;
    pub const VBLANK: u8 = 0x10;
    pub const SPRITE_SCAN: u8 = 0x20;
    pub const LINE_COMPARE: u8 = 0x40;
    pub const ALL: u8 = 0x78;
}

/// Modo de la pantalla, con el número que se lee en STAT.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    HBlank = 0,
    VBlank = 1,
    SpriteScan = 2,
    Drawing = 3,
}

/// Qué memoria de vídeo está usando la pantalla y no puede tocar el procesador.
#[derive(Clone, Copy, Default)]
struct Locks {
    sprite_read: bool,
    sprite_write: bool,
    video_read: bool,
    video_write: bool,
}

#[derive(Clone, Copy, Default)]
struct Sprite {
    y: u8,
    x: u8,
    tile: u8,
    attributes: u8,
}

/// Registros que el dibujado consulta en cada punto.
#[derive(Clone)]
struct Registers {
    lcdc: u8,
    scroll_y: u8,
    scroll_x: u8,
    window_y: u8,
    window_x: u8,
    background_palette: u8,
    sprite_palettes: [u8; 2],
}

impl Registers {
    fn has(&self, bit: u8) -> bool {
        self.lcdc & bit != 0
    }
}

#[derive(Clone)]
pub struct Ppu {
    registers: Registers,
    video_ram: Box<[u8; 0x2000]>,
    sprite_ram: [u8; 0xA0],

    line: u8,
    dot: u16,
    /// LY tal como se lee, que en la línea 153 no coincide con la real.
    visible_line: u8,
    /// Línea que se compara con LYC; hay ciclos en que no se compara ninguna.
    compared_line: Option<u8>,
    line_compare: u8,
    lines_match: bool,

    /// Modo que se lee en STAT.
    mode: Mode,
    /// Modo que pide interrupción, que va por detrás del que se lee.
    interrupt_mode: Option<Mode>,
    interrupt_select: u8,
    /// Suma de todos los motivos: solo interrumpe al pasar de falso a cierto.
    interrupt_line: bool,
    locks: Locks,

    sprites: Vec<Sprite>,
    drawing: Drawing,
    /// Punto en que salió el último píxel de la línea.
    drawing_end: u16,
    /// La primera línea tras encender la pantalla no busca sprites.
    first_line_after_on: bool,
    /// La primera imagen tras encender la pantalla no llega a verse.
    skip_frame: bool,
    canvas: Box<[u8; PIXELS]>,
    frame: Box<[u8; PIXELS]>,
}

/// Sprites que caben en una línea.
const SPRITES_PER_LINE: usize = 10;

impl Ppu {
    pub fn new() -> Self {
        Self {
            registers: Registers {
                lcdc: 0x91,
                scroll_y: 0,
                scroll_x: 0,
                window_y: 0,
                window_x: 0,
                background_palette: 0xFC,
                sprite_palettes: [0xFF; 2],
            },
            video_ram: Box::new([0; 0x2000]),
            sprite_ram: [0; 0xA0],
            // El arranque original acaba en la línea 153, con LY ya a cero. El
            // punto lo acota `boot_hwio` de Mooneye.
            line: LAST_LINE,
            dot: 400,
            visible_line: 0,
            compared_line: Some(0),
            line_compare: 0,
            lines_match: true,
            mode: Mode::VBlank,
            interrupt_mode: Some(Mode::VBlank),
            interrupt_select: 0,
            interrupt_line: false,
            locks: Locks::default(),
            sprites: Vec::with_capacity(SPRITES_PER_LINE),
            drawing: Drawing::new(),
            drawing_end: 0,
            first_line_after_on: false,
            skip_frame: false,
            canvas: Box::new([0; PIXELS]),
            frame: Box::new([0; PIXELS]),
        }
    }

    pub fn frame(&self) -> &[u8] {
        &self.frame[..]
    }

    pub fn canvas(&self) -> &[u8] {
        &self.canvas[..]
    }

    /// Avanza un ciclo de máquina (4 puntos).
    pub fn tick(&mut self, sprites_busy: bool, interrupts: &mut Interrupts) {
        if !self.registers.has(lcdc::LCD_ON) {
            return;
        }
        for _ in 0..4 {
            self.dot += 1;
            if self.dot == DOTS_PER_LINE {
                self.dot = 0;
                self.line = if self.line == LAST_LINE {
                    0
                } else {
                    self.line + 1
                };
            }
            if self.line < VBLANK_LINE {
                self.picture_dot(sprites_busy);
            } else {
                self.vblank_dot(interrupts);
            }
            self.update_interrupt(interrupts);
        }
    }

    /// Un punto de las líneas que se ven.
    fn picture_dot(&mut self, sprites_busy: bool) {
        if self.line == self.registers.window_y {
            self.drawing.reach_window();
        }
        match self.dot {
            0 => {
                self.locks.sprite_read = true;
                self.mode = Mode::HBlank;
                self.sprites.clear();
                if self.line != 0 {
                    self.visible_line = self.line;
                    self.compared_line = None;
                }
            }
            4 => {
                self.locks.sprite_write = true;
                self.mode = Mode::SpriteScan;
                self.interrupt_mode = Some(Mode::SpriteScan);
                self.compared_line = Some(self.line);
            }
            5 => self.interrupt_mode = None,
            80 if !self.first_line_after_on => {
                self.locks.sprite_write = false;
                self.locks.video_read = true;
            }
            84 => {
                self.mode = Mode::Drawing;
                self.locks = Locks {
                    sprite_read: true,
                    sprite_write: true,
                    video_read: true,
                    video_write: true,
                };
            }
            _ => {}
        }
        match self.dot {
            1..=80 if self.dot % 2 == 0 && !self.first_line_after_on && !sprites_busy => {
                self.scan_sprite(usize::from(self.dot / 2 - 1));
            }
            1..=80 => {}
            81 => {
                self.drawing.start_line();
                self.draw_dot();
            }
            82.. if self.drawing.is_running() => self.draw_dot(),
            dot if dot == self.drawing_end + 1 => {
                self.mode = Mode::HBlank;
                self.locks = Locks::default();
                self.first_line_after_on = false;
            }
            dot if dot == self.drawing_end + HBLANK_INTERRUPT_DELAY => {
                self.interrupt_mode = Some(Mode::HBlank);
            }
            _ => {}
        }
    }

    fn draw_dot(&mut self) {
        let start = usize::from(self.line) * SCREEN_WIDTH;
        self.drawing.step(
            self.line,
            &self.registers,
            &self.video_ram,
            &self.sprites,
            &mut self.canvas[start..start + SCREEN_WIDTH],
        );
        if !self.drawing.is_running() {
            self.drawing_end = self.dot;
        }
    }

    /// Un punto de las diez líneas de descanso.
    fn vblank_dot(&mut self, interrupts: &mut Interrupts) {
        match (self.line, self.dot) {
            (_, 0) => {
                self.visible_line = self.line;
                self.compared_line = None;
            }
            (VBLANK_LINE, 4) => {
                self.compared_line = Some(self.line);
                self.mode = Mode::VBlank;
                // El aviso de búsqueda de sprites también salta aquí.
                self.interrupt_mode = Some(Mode::SpriteScan);
                self.update_interrupt(interrupts);
                self.interrupt_mode = Some(Mode::VBlank);
                interrupts.request(Interrupt::VBlank);
                self.finish_frame();
            }
            (LAST_LINE, 4) => {
                self.visible_line = 0;
                self.compared_line = Some(LAST_LINE);
            }
            (LAST_LINE, 8) => self.compared_line = None,
            (LAST_LINE, 12) => self.compared_line = Some(0),
            (_, 4) => self.compared_line = Some(self.line),
            _ => {}
        }
    }

    fn finish_frame(&mut self) {
        self.drawing.finish_frame();
        if std::mem::take(&mut self.skip_frame) {
            self.frame.fill(0);
        } else {
            self.frame.copy_from_slice(&self.canvas[..]);
        }
    }

    fn scan_sprite(&mut self, index: usize) {
        let bytes = &self.sprite_ram[index * 4..index * 4 + 4];
        let height = if self.registers.has(lcdc::TALL_SPRITES) {
            16
        } else {
            8
        };
        // La Y se guarda con 16 de más, para poder asomar por arriba.
        let row = (self.line + 16).wrapping_sub(bytes[0]);
        if row < height && self.sprites.len() < SPRITES_PER_LINE {
            self.sprites.push(Sprite {
                y: bytes[0],
                x: bytes[1],
                tile: bytes[2],
                attributes: bytes[3],
            });
        }
    }

    fn update_interrupt(&mut self, interrupts: &mut Interrupts) {
        self.lines_match = self.compared_line == Some(self.line_compare);
        self.update_interrupt_line(interrupts);
    }

    fn update_interrupt_line(&mut self, interrupts: &mut Interrupts) {
        let by_mode = match self.interrupt_mode {
            Some(Mode::HBlank) => stat::HBLANK,
            Some(Mode::VBlank) => stat::VBLANK,
            Some(Mode::SpriteScan) => stat::SPRITE_SCAN,
            _ => 0,
        };
        let by_line = if self.lines_match {
            stat::LINE_COMPARE
        } else {
            0
        };
        let active = self.interrupt_select & (by_mode | by_line) != 0;
        if active && !self.interrupt_line {
            interrupts.request(Interrupt::LcdStat);
        }
        self.interrupt_line = active;
    }

    pub fn read_register(&self, address: u16) -> u8 {
        let r = &self.registers;
        match address {
            0xFF40 => r.lcdc,
            0xFF41 => {
                0x80 | self.interrupt_select | u8::from(self.lines_match) << 2 | self.mode as u8
            }
            0xFF42 => r.scroll_y,
            0xFF43 => r.scroll_x,
            0xFF44 => self.visible_line,
            0xFF45 => self.line_compare,
            0xFF47 => r.background_palette,
            0xFF48 => r.sprite_palettes[0],
            0xFF49 => r.sprite_palettes[1],
            0xFF4A => r.window_y,
            0xFF4B => r.window_x,
            _ => 0xFF,
        }
    }

    pub fn write_register(&mut self, address: u16, value: u8, interrupts: &mut Interrupts) {
        let r = &mut self.registers;
        match address {
            0xFF40 => self.write_lcdc(value, interrupts),
            0xFF41 => {
                // Fallo del chip original: durante un instante es como si se
                // hubieran elegido todos los motivos a la vez.
                self.interrupt_select = stat::ALL;
                self.update_interrupt_line(interrupts);
                self.interrupt_select = value & stat::ALL;
                self.update_interrupt_line(interrupts);
            }
            0xFF42 => r.scroll_y = value,
            0xFF43 => r.scroll_x = value,
            0xFF45 => {
                self.line_compare = value;
                // Con la pantalla apagada no se compara nada.
                if r.has(lcdc::LCD_ON) {
                    self.update_interrupt(interrupts);
                }
            }
            0xFF47 => r.background_palette = value,
            0xFF48 => r.sprite_palettes[0] = value,
            0xFF49 => r.sprite_palettes[1] = value,
            0xFF4A => r.window_y = value,
            0xFF4B => r.window_x = value,
            _ => {}
        }
    }

    fn write_lcdc(&mut self, value: u8, interrupts: &mut Interrupts) {
        let was_on = self.registers.has(lcdc::LCD_ON);
        self.registers.lcdc = value;
        let is_on = self.registers.has(lcdc::LCD_ON);
        if was_on && !is_on {
            self.line = 0;
            self.visible_line = 0;
            self.mode = Mode::HBlank;
            self.interrupt_mode = None;
            self.locks = Locks::default();
            self.sprites.clear();
            self.drawing = Drawing::new();
            self.canvas.fill(0);
            self.frame.fill(0);
        } else if !was_on && is_on {
            // Al encender, la línea 0 arranca ya empezada.
            self.dot = 4;
            self.compared_line = Some(0);
            self.first_line_after_on = true;
            self.skip_frame = true;
            self.update_interrupt(interrupts);
        }
    }

    /// Lo que hay en la memoria de vídeo, sin mirar si está ocupada.
    pub fn peek_video(&self, address: u16) -> u8 {
        self.video_ram[usize::from(address & 0x1FFF)]
    }

    pub fn peek_sprites(&self, address: u16) -> u8 {
        self.sprite_ram[usize::from(address & 0xFF)]
    }

    pub fn can_read_video(&self) -> bool {
        !self.locks.video_read
    }

    pub fn can_read_sprites(&self) -> bool {
        !self.locks.sprite_read
    }

    pub fn write_video(&mut self, address: u16, value: u8) {
        if !self.locks.video_write {
            self.video_ram[usize::from(address & 0x1FFF)] = value;
        }
    }

    pub fn write_sprites(&mut self, address: u16, value: u8) {
        if !self.locks.sprite_write {
            self.sprite_ram[usize::from(address & 0xFF)] = value;
        }
    }

    /// La copia DMA escribe siempre, esté la pantalla como esté.
    pub fn copy_sprite_byte(&mut self, index: u8, value: u8) {
        self.sprite_ram[usize::from(index)] = value;
    }
}

state!(
    enum Mode {
        HBlank,
        VBlank,
        SpriteScan,
        Drawing,
    }
);

state!(struct Locks { sprite_read, sprite_write, video_read, video_write });

state!(struct Sprite { y, x, tile, attributes });

state!(struct Registers { lcdc, scroll_y, scroll_x, window_y, window_x, background_palette, sprite_palettes });

state!(struct Ppu { registers, video_ram, sprite_ram, line, dot, visible_line, compared_line, line_compare, lines_match, mode, interrupt_mode, interrupt_select, interrupt_line, locks, sprites, drawing, drawing_end, first_line_after_on, skip_frame, canvas, frame });
