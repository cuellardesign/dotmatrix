#![forbid(unsafe_code)]
// Sin consola negra detrás de la ventana.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod speaker;

use dotmatrix_core::{Button, GameBoy, Rewind, SCREEN_HEIGHT, SCREEN_WIDTH};
use dotmatrix_desktop::{BatteryFile, FrameClock, Input, Palette, Source, draw, write_atomic};
use gilrs::{Axis, EventType, Gilrs};
use softbuffer::{Context, Surface};
use speaker::Speaker;
use std::error::Error;
use std::io::ErrorKind;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

static BLANK: [u8; SCREEN_WIDTH * SCREEN_HEIGHT] = [0; SCREEN_WIDTH * SCREEN_HEIGHT];
const INITIAL_SCALE: u32 = 4;
/// A partir de aquí la palanca cuenta como cruceta.
const STICK_THRESHOLD: f32 = 0.5;

/// Cada cuánto se mira si hay partida que guardar o si ha vuelto el sonido.
const CHECK_INTERVAL: Duration = Duration::from_secs(1);
/// Lo que dura un aviso en el título.
const NOTICE_TIME: Duration = Duration::from_secs(2);

/// Memoria para rebobinar: varios minutos en casi todos los juegos.
const REWIND_BYTES: usize = 32 << 20;

const PALETTES: [Palette; 2] = [
    // El verde de la pantalla original.
    Palette {
        shades: [0xC4CFA1, 0x8B956D, 0x4D533C, 0x1F1F1F],
        border: 0x15170F,
    },
    Palette {
        shades: [0xFFFFFF, 0xAAAAAA, 0x555555, 0x000000],
        border: 0x111111,
    },
];

fn main() -> Result<(), Box<dyn Error>> {
    let rom = std::env::args_os().nth(1).map(PathBuf::from);
    let result = run(rom);
    if let Err(error) = &result {
        // Aquí ya no hay ventana: se espera a que se cierre el aviso.
        let _ = show_error(format!("Dotmatrix ha tenido que cerrarse: {error}")).join();
    }
    result
}

fn run(rom: Option<PathBuf>) -> Result<(), Box<dyn Error>> {
    let events = EventLoop::with_user_event().build()?;
    let mut app = App::new(rom, events.create_proxy());
    events.run_app(&mut app)?;
    app.failure.map_or(Ok(()), Err)
}

/// Respuesta del cuadro de abrir: el archivo elegido, si lo hay.
struct Chosen(Option<PathBuf>);

struct View {
    window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
}

struct App {
    view: Option<View>,
    /// ROM que se abre al arrancar.
    initial_rom: Option<PathBuf>,
    game: Option<GameBoy>,
    /// Archivo del juego: la partida y el estado van a su lado.
    rom: PathBuf,
    battery: Option<BatteryFile>,
    speaker: Option<Speaker>,
    muted: bool,
    next_check: Instant,
    notice: Option<(&'static str, Instant)>,
    paused: bool,
    rewind: Rewind,
    /// Se está manteniendo la tecla de rebobinar.
    rewinding: bool,
    /// El cuadro de abrir está en pantalla y el juego espera.
    choosing: bool,
    proxy: EventLoopProxy<Chosen>,
    /// Lo que ha obligado a cerrar.
    failure: Option<Box<dyn Error>>,
    palette: usize,
    clock: FrameClock,
    input: Input,
    gamepads: Option<Gilrs>,
}

impl App {
    fn new(initial_rom: Option<PathBuf>, proxy: EventLoopProxy<Chosen>) -> Self {
        Self {
            view: None,
            initial_rom,
            game: None,
            rom: PathBuf::new(),
            battery: None,
            speaker: None,
            muted: false,
            next_check: Instant::now(),
            notice: None,
            paused: false,
            rewind: Rewind::new(REWIND_BYTES),
            rewinding: false,
            choosing: false,
            proxy,
            failure: None,
            palette: 0,
            clock: FrameClock::new(Instant::now()),
            input: Input::default(),
            // Sin mandos también se juega.
            gamepads: Gilrs::new().ok(),
        }
    }

    /// Va en otro hilo: Windows no enseña un cuadro mientras la ventana que lo
    /// abre tenga algo pendiente de pintar, y aquí siempre lo hay.
    fn open_dialog(&mut self) {
        if self.choosing {
            return;
        }
        self.choosing = true;
        let mut dialog = rfd::FileDialog::new()
            .set_title("Abrir un juego de Game Boy")
            .add_filter("Juegos de Game Boy", &["gb", "gbc"]);
        if let Some(view) = &self.view {
            dialog = dialog.set_parent(&view.window);
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            // Si la ventana ya se ha cerrado, no queda nadie a quien avisar.
            let _ = proxy.send_event(Chosen(dialog.pick_file()));
        });
    }

    /// Guarda lo pendiente antes de dejar el juego actual.
    fn close_game(&mut self) {
        if let (Some(battery), Some(game)) = (&mut self.battery, &self.game)
            && let Err(error) = battery.close(game, now())
        {
            // Se espera a que se lea: puede que el programa esté cerrándose.
            let _ = show_save_error(&error).join();
        }
        self.battery = None;
        self.game = None;
    }

    /// Lo que se mira de vez en cuando, con el juego en marcha.
    fn check(&mut self) {
        if let (Some(battery), Some(game)) = (&mut self.battery, &self.game)
            && let Err(error) = battery.check(game, now())
        {
            show_save_error(&error);
        }
        if self.speaker.as_ref().is_none_or(Speaker::is_broken) {
            // Sin tarjeta se juega igual, en silencio, y se vuelve a probar.
            self.speaker = Speaker::open(self.muted).ok();
        }
    }

    fn save_state(&mut self) {
        let Some(game) = &self.game else { return };
        match write_atomic(&self.state_path(), &game.save_state()) {
            Ok(()) => self.notify("estado guardado"),
            Err(error) => {
                show_error(format!("No se puede guardar el estado:\n{error}"));
            }
        }
    }

    fn load_state(&mut self) {
        let path = self.state_path();
        let Some(game) = &mut self.game else { return };
        let result = match std::fs::read(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                self.notify("no hay ningún estado guardado");
                return;
            }
            Err(error) => Err(error.to_string()),
            Ok(state) => {
                self.rewind.cut();
                game.load_state(&state).map_err(|error| error.to_string())
            }
        };
        match result {
            Ok(()) => {
                // Los botones del momento en que se guardó ya no cuentan.
                self.sync_buttons();
                self.notify("estado cargado");
            }
            Err(error) => {
                show_error(format!("No se puede cargar el estado:\n{error}"));
            }
        }
    }

    fn state_path(&self) -> PathBuf {
        self.rom.with_extension("estado")
    }

    fn notify(&mut self, text: &'static str) {
        self.notice = Some((text, Instant::now() + NOTICE_TIME));
        self.refresh();
    }

    fn load(&mut self, path: &Path) {
        let game = std::fs::read(path)
            .map_err(|error| error.to_string())
            .and_then(|rom| GameBoy::new(rom).map_err(|error| error.to_string()));
        match game {
            Ok(mut game) => {
                self.close_game();
                self.battery = match BatteryFile::open(path, &mut game, now()) {
                    Ok(battery) => battery,
                    Err(error) => {
                        show_error(format!(
                            "No se puede usar la partida guardada de {}:\n{error}.\n\n\
                             Ese archivo no se tocará, y lo que juegues ahora no se guardará.",
                            path.display()
                        ));
                        None
                    }
                };
                self.game = Some(game);
                self.rom = path.to_path_buf();
                self.paused = false;
                self.rewind = Rewind::new(REWIND_BYTES);
                self.clock = FrameClock::new(Instant::now());
                self.sync_buttons();
            }
            Err(error) => {
                show_error(format!("No se puede abrir {}:\n{error}", path.display()));
            }
        }
        self.refresh();
    }

    /// Pone el título al día y pide pintar.
    fn refresh(&self) {
        let Some(view) = &self.view else { return };
        let title = if self.game.is_none() {
            "Dotmatrix — pulsa O o arrastra un juego aquí".to_string()
        } else {
            let name = self.rom.file_stem().unwrap_or_default().to_string_lossy();
            let details: Vec<&str> = [
                self.paused.then_some("en pausa"),
                self.muted.then_some("sin sonido"),
                self.notice.map(|(text, _)| text),
            ]
            .into_iter()
            .flatten()
            .collect();
            if details.is_empty() {
                format!("Dotmatrix — {name}")
            } else {
                format!("Dotmatrix — {name} ({})", details.join(", "))
            }
        };
        view.window.set_title(&title);
        view.window.request_redraw();
    }

    fn set_button(&mut self, source: Source, button: Button, pressed: bool) {
        if self.input.set(source, button, pressed)
            && let Some(game) = &mut self.game
        {
            game.set_button(button, pressed);
        }
    }

    fn sync_buttons(&mut self) {
        if let Some(game) = &mut self.game {
            for button in Button::ALL {
                game.set_button(button, self.input.is_held(button));
            }
        }
    }

    fn key(&mut self, code: KeyCode, pressed: bool, repeat: bool) {
        if let Some(button) = key_to_button(code) {
            self.set_button(Source::Keyboard, button, pressed);
            return;
        }
        if code == KeyCode::KeyR {
            self.rewinding = pressed;
            if !pressed {
                // Mandan los botones que se pulsan ahora, no los de entonces.
                self.sync_buttons();
            }
            return;
        }
        if !pressed || repeat {
            return;
        }
        match code {
            KeyCode::KeyO => self.open_dialog(),
            KeyCode::KeyP if self.game.is_some() => {
                self.paused = !self.paused;
                self.clock = FrameClock::new(Instant::now());
                self.refresh();
            }
            KeyCode::KeyM => {
                self.muted = !self.muted;
                if let Some(speaker) = &self.speaker {
                    speaker.set_muted(self.muted);
                }
                self.refresh();
            }
            KeyCode::F5 => self.save_state(),
            KeyCode::F9 => self.load_state(),
            KeyCode::KeyC => {
                self.palette = (self.palette + 1) % PALETTES.len();
                self.refresh();
            }
            KeyCode::F11 => self.toggle_fullscreen(true),
            KeyCode::Escape => self.toggle_fullscreen(false),
            _ => {}
        }
    }

    /// Entra o sale de pantalla completa; con `can_enter` a falso, solo sale.
    fn toggle_fullscreen(&self, can_enter: bool) {
        if let Some(view) = &self.view {
            let enter = can_enter && view.window.fullscreen().is_none();
            view.window
                .set_fullscreen(enter.then_some(Fullscreen::Borderless(None)));
        }
    }

    fn read_gamepads(&mut self) {
        while let Some(event) = self.gamepads.as_mut().and_then(Gilrs::next_event) {
            match event.event {
                EventType::ButtonPressed(button, _) | EventType::ButtonReleased(button, _) => {
                    let pressed = matches!(event.event, EventType::ButtonPressed(..));
                    if let Some(button) = pad_to_button(button) {
                        self.set_button(Source::Gamepad, button, pressed);
                    }
                }
                EventType::AxisChanged(axis, value, _) => {
                    let (negative, positive) = match axis {
                        Axis::LeftStickX => (Button::Left, Button::Right),
                        Axis::LeftStickY => (Button::Down, Button::Up),
                        _ => continue,
                    };
                    self.set_button(Source::Stick, negative, value < -STICK_THRESHOLD);
                    self.set_button(Source::Stick, positive, value > STICK_THRESHOLD);
                }
                EventType::Disconnected => {
                    self.input.release(Source::Gamepad);
                    self.input.release(Source::Stick);
                    self.sync_buttons();
                }
                _ => {}
            }
        }
    }

    fn paint(&mut self) -> Result<(), softbuffer::SoftBufferError> {
        let Some(view) = &mut self.view else {
            return Ok(());
        };
        let size = view.window.inner_size();
        // Minimizada mide cero y no hay nada que pintar.
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(());
        };
        view.surface.resize(width, height)?;
        let mut buffer = view.surface.buffer_mut()?;
        let frame = self.game.as_ref().map_or(&BLANK[..], GameBoy::frame);
        draw(
            frame,
            &PALETTES[self.palette],
            &mut buffer,
            size.width as usize,
            size.height as usize,
        );
        buffer.present()
    }
}

impl ApplicationHandler<Chosen> for App {
    fn user_event(&mut self, _: &ActiveEventLoop, Chosen(path): Chosen) {
        self.choosing = false;
        self.clock = FrameClock::new(Instant::now());
        if let Some(path) = path {
            self.load(&path);
        }
    }

    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        match create_view(events) {
            Ok(view) => self.view = Some(view),
            Err(error) => {
                self.failure = Some(error);
                events.exit();
                return;
            }
        }
        self.refresh();
        if let Some(path) = self.initial_rom.take() {
            self.load(&path);
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(_) => self.refresh(),
            WindowEvent::DroppedFile(path) => self.load(&path),
            WindowEvent::Focused(false) => {
                self.rewinding = false;
                self.input.release(Source::Keyboard);
                self.sync_buttons();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.key(code, event.state == ElementState::Pressed, event.repeat);
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.paint() {
                    self.failure = Some(error.into());
                    events.exit();
                }
            }
            _ => {}
        }
    }

    /// Último aviso antes de cerrar, sea cual sea el motivo.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.close_game();
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.read_gamepads();
        let now = Instant::now();
        if self.notice.is_some_and(|(_, end)| end <= now) {
            self.notice = None;
            self.refresh();
        }
        if self.game.is_some() && self.next_check <= now {
            self.next_check = now + CHECK_INTERVAL;
            self.check();
        }
        let Some(game) = self
            .game
            .as_mut()
            .filter(|_| !self.paused && !self.choosing)
        else {
            // En pausa se sigue mirando si queda partida por guardar.
            events.set_control_flow(if self.game.is_some() {
                ControlFlow::WaitUntil(self.next_check)
            } else {
                ControlFlow::Wait
            });
            return;
        };
        let frames = self.clock.due(Instant::now());
        for _ in 0..frames {
            if self.rewinding {
                self.rewind.back(game);
                continue;
            }
            let held = Button::ALL.map(|button| self.input.is_held(button).then_some(button));
            let held: Vec<Button> = held.into_iter().flatten().collect();
            self.rewind.record(game, &held);
            game.run_frame();
            if let Some(speaker) = &mut self.speaker {
                speaker.play(game.audio());
            }
        }
        if frames > 0
            && let Some(view) = &self.view
        {
            view.window.request_redraw();
        }
        events.set_control_flow(ControlFlow::WaitUntil(self.clock.next()));
    }
}

/// Segundos desde 1970, para el reloj de los cartuchos que lo llevan.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn show_save_error(error: &str) -> JoinHandle<()> {
    show_error(format!(
        "No se puede guardar la partida:\n{error}\n\nSe seguirá intentando mientras juegues."
    ))
}

fn create_view(events: &ActiveEventLoop) -> Result<View, Box<dyn Error>> {
    let (width, height) = (SCREEN_WIDTH as u32, SCREEN_HEIGHT as u32);
    let attributes = Window::default_attributes()
        .with_inner_size(LogicalSize::new(
            width * INITIAL_SCALE,
            height * INITIAL_SCALE,
        ))
        .with_min_inner_size(PhysicalSize::new(width, height));
    let window = Rc::new(events.create_window(attributes)?);
    let context = Context::new(window.clone())?;
    let surface = Surface::new(&context, window.clone())?;
    Ok(View { window, surface })
}

/// En otro hilo por lo mismo que `open_dialog`.
fn show_error(message: String) -> JoinHandle<()> {
    let dialog = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Dotmatrix")
        .set_description(message);
    std::thread::spawn(move || {
        dialog.show();
    })
}

fn key_to_button(code: KeyCode) -> Option<Button> {
    Some(match code {
        KeyCode::ArrowRight => Button::Right,
        KeyCode::ArrowLeft => Button::Left,
        KeyCode::ArrowUp => Button::Up,
        KeyCode::ArrowDown => Button::Down,
        KeyCode::KeyX => Button::A,
        KeyCode::KeyZ => Button::B,
        KeyCode::Backspace | KeyCode::ShiftRight => Button::Select,
        KeyCode::Enter => Button::Start,
        _ => return None,
    })
}

fn pad_to_button(button: gilrs::Button) -> Option<Button> {
    use gilrs::Button as Pad;
    Some(match button {
        Pad::DPadRight => Button::Right,
        Pad::DPadLeft => Button::Left,
        Pad::DPadUp => Button::Up,
        Pad::DPadDown => Button::Down,
        Pad::South => Button::A,
        Pad::East | Pad::West => Button::B,
        Pad::Select => Button::Select,
        Pad::Start => Button::Start,
        _ => return None,
    })
}
