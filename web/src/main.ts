import "@fontsource-variable/gabarito";
import "./style.css";
import { BatteryKeeper } from "./battery.ts";
import { FrameClock } from "./clock.ts";
import { listenToKeyboard, listenToTouch, readGamepads, showButton } from "./controls.ts";
import { Debugger } from "./debugger.ts";
import { BUTTONS, Input } from "./input.ts";
import { NameSpeaker } from "./name.ts";
import { Screen, showsConsole } from "./screen.ts";
import { Speaker } from "./speaker.ts";
import { load, save } from "./storage.ts";
import init, { Console } from "./wasm/dotmatrix_web.js";
import wasmUrl from "./wasm/dotmatrix_web_bg.wasm?url";

/** El cartucho más grande que existió tiene 8 MB. */
const MAX_ROM = 8 * 1024 * 1024;
const CHECK_INTERVAL = 1000;
const MESSAGE_TIME = 3000;

const find = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const page = {
  play: find<HTMLButtonElement>("play"),
  playLabel: find("play-label"),
  stage: find("stage"),
  status: find("status"),
  pause: find<HTMLButtonElement>("pause"),
  mute: find<HTMLButtonElement>("mute"),
  saveState: find<HTMLButtonElement>("save-state"),
  loadState: find<HTMLButtonElement>("load-state"),
  rewind: find<HTMLButtonElement>("rewind"),
  inside: find<HTMLButtonElement>("inside"),
  slow: find<HTMLButtonElement>("slow"),
  palette: find<HTMLButtonElement>("palette"),
  fullscreen: find<HTMLButtonElement>("fullscreen"),
  open: find<HTMLButtonElement>("open"),
  options: find<HTMLButtonElement>("options"),
  menu: find("menu"),
  file: find<HTMLInputElement>("file"),
  touch: find("touch"),
};

interface Game {
  console: Console;
  id: string;
  battery: BatteryKeeper | undefined;
}

const screen = new Screen(find<HTMLCanvasElement>("screen"));
const nameSpeaker = new NameSpeaker(document.querySelector<SVGElement>("#speaker")!);
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
const input = new Input((button, pressed) => {
  showButton(page.touch, button, pressed);
  game?.console.setButton(BUTTONS.indexOf(button), pressed);
});
let game: Game | undefined;
/** El juego andando solo y en silencio hasta que se pulsa Jugar. */
let demo: Console | undefined;
let speaker: Speaker | undefined;
let paused = false;
/** Se está manteniendo pulsado Rebobinar. */
let rewinding = false;
/** Una línea de la pantalla en cada paso, para ver cómo se dibuja. */
let slow = false;
let muted = false;
let messageTimer = 0;
let clock = new FrameClock(performance.now());
const inside = new Debugger({
  console: () => game?.console,
  moved: () => {
    setPaused(true);
    showDrawing();
    say("En pausa");
  },
  say,
});

const now = () => Math.floor(Date.now() / 1000);
const describe = (error: unknown) => (error instanceof Error ? error.message : String(error));

function say(text: string, isError = false): void {
  page.status.textContent = text;
  page.status.classList.toggle("error", isError);
  page.status.classList.add("fresh");
  clearTimeout(messageTimer);
  messageTimer = window.setTimeout(() => page.status.classList.remove("fresh"), MESSAGE_TIME);
}

/** Enseña la imagen a medio dibujar, con la línea actual marcada. */
function showDrawing(): void {
  if (!game) return;
  screen.draw(game.console.drawing() as Uint8Array<ArrayBuffer>, game.console.line);
  inside.refresh();
}

function toggleInside(): void {
  if (!showsConsole.matches) return;
  inside.toggle();
  page.inside.setAttribute("aria-pressed", String(inside.isOpen));
  if (!inside.isOpen && slow) toggleSlow();
  screen.resize();
}

function setMenu(open: boolean): void {
  document.body.classList.toggle("menu-open", open);
  page.options.setAttribute("aria-expanded", String(open));
}

function toggleSlow(): void {
  slow = !slow;
  page.slow.setAttribute("aria-pressed", String(slow));
  if (slow && paused) setPaused(false);
  if (game) say(slow ? "Cámara lenta" : "Seguimos");
  clock = new FrameClock(performance.now());
}

function setRewinding(value: boolean): void {
  if (!game || rewinding === value) return;
  rewinding = value;
  document.body.classList.toggle("rewinding", rewinding);
  say(rewinding ? "Rebobinando" : paused ? "En pausa" : "Seguimos");
}

/** Pone un juego. El anterior sigue si el nuevo no vale. */
async function start(rom: Uint8Array, name: string): Promise<void> {
  speaker ??= await Speaker.open();
  speaker.wake();
  await game?.battery?.flush().catch(() => {});

  const console = new Console(rom, speaker.sampleRate);
  const id = console.id;
  let battery: BatteryKeeper | undefined;
  let message = speaker.works ? `Jugando a ${name}` : `Jugando a ${name}, sin sonido en este navegador`;
  let failed = false;
  try {
    const saved = await load(id, "battery");
    if (saved) console.loadBattery(saved, now());
    battery = new BatteryKeeper(
      { batteryRam: () => console.batteryRam(), battery: () => console.battery(now()) },
      (bytes) => save(id, "battery", bytes),
    );
  } catch (error) {
    // Sin vigilante no se escribe encima de lo que hubiera.
    message = `Esta partida no se va a guardar: ${describe(error)}`;
    failed = true;
  }

  game?.console.free();
  demo?.free();
  demo = undefined;
  game = { console, id, battery };
  inside.forget();
  inside.applyStops();
  for (const button of input.held()) console.setButton(BUTTONS.indexOf(button), true);
  document.body.classList.add("playing");
  for (const button of [page.pause, page.mute, page.saveState, page.loadState, page.rewind]) button.disabled = false;
  setPaused(false);
  say(message, failed);
  page.stage.focus({ preventScroll: true });
}

function setPaused(value: boolean): void {
  paused = value;
  clock = new FrameClock(performance.now());
  page.pause.setAttribute("aria-pressed", String(paused));
  document.body.classList.toggle("paused", paused);
}

function togglePause(): void {
  if (!game) return;
  setPaused(!paused);
  say(paused ? "En pausa" : "Seguimos");
}

function toggleMute(): void {
  if (!speaker) return;
  muted = !muted;
  speaker.muted = muted;
  page.mute.setAttribute("aria-pressed", String(muted));
  say(muted ? "Sonido quitado" : "Sonido puesto");
}

async function saveState(): Promise<void> {
  if (!game) return;
  try {
    await save(game.id, "state", game.console.saveState());
    say("Punto guardado");
  } catch (error) {
    say(`No se ha podido guardar: ${describe(error)}`, true);
  }
}

async function loadState(): Promise<void> {
  const current = game;
  if (!current) return;
  try {
    const state = await load(current.id, "state");
    // Mientras se leía puede haberse cambiado de juego.
    if (current !== game) return;
    if (!state) return say("Todavía no has guardado ningún punto");
    current.console.loadState(state);
    // Los botones del momento en que se guardó ya no cuentan.
    const held = input.held();
    BUTTONS.forEach((button, i) => current.console.setButton(i, held.includes(button)));
    screen.draw(current.console.frame() as Uint8Array<ArrayBuffer>);
    say("De vuelta al punto guardado");
  } catch (error) {
    say(`No se ha podido volver: ${describe(error)}`, true);
  }
}

async function openFile(file: File | undefined): Promise<void> {
  if (!file) return;
  try {
    if (file.size > MAX_ROM) throw new Error("es demasiado grande para ser un juego de Game Boy");
    await start(new Uint8Array(await file.arrayBuffer()), file.name.replace(/\.\w+$/, ""));
  } catch (error) {
    say(`No se puede abrir ${file.name}: ${describe(error)}`, true);
  }
}

function toggleFullscreen(): void {
  const change = document.fullscreenElement
    ? document.exitFullscreen()
    : document.documentElement.requestFullscreen();
  change.catch((error) => say(`No se puede usar la pantalla completa: ${describe(error)}`, true));
}

function loop(time: number): void {
  requestAnimationFrame(loop);
  readGamepads(input);
  const frames = clock.due(time);
  if (game && rewinding) {
    nameSpeaker.push();
    let moved = true;
    for (let i = 0; i < frames && moved; i++) moved = game.console.rewind();
    if (!moved) say("No hay nada más atrás");
    if (frames > 0) screen.draw(game.console.frame() as Uint8Array<ArrayBuffer>);
    inside.tick();
    return;
  }
  if (paused) return nameSpeaker.push();
  if (game && slow) {
    nameSpeaker.push();
    if (frames > 0) {
      game.console.stepLine();
      screen.draw(game.console.drawing() as Uint8Array<ArrayBuffer>, game.console.line);
      inside.tick();
    }
    return;
  }
  if (!game || !speaker) {
    for (let i = 0; i < frames; i++) demo?.runFrame(1);
    if (demo && frames > 0) screen.draw(demo.frame() as Uint8Array<ArrayBuffer>);
    return;
  }
  for (let i = 0; i < frames; i++) {
    const samples = game.console.runFrame(speaker.speed) as Float32Array;
    if (showsConsole.matches && !reducedMotion.matches) nameSpeaker.push(muted ? undefined : samples);
    speaker.play(samples);
    if (game.console.stopped) {
      setPaused(true);
      showDrawing();
      return say("Parado donde has dicho");
    }
  }
  if (frames > 0) inside.tick();
  if (frames > 0) screen.draw(game.console.frame() as Uint8Array<ArrayBuffer>);
}

function listen(): void {
  const actions: [HTMLButtonElement, () => void][] = [
    [page.pause, togglePause],
    [page.mute, toggleMute],
    [page.saveState, () => void saveState()],
    [page.loadState, () => void loadState()],
    [page.palette, () => screen.nextPalette()],
    [page.fullscreen, toggleFullscreen],
    [page.inside, toggleInside],
    [page.slow, toggleSlow],
    [page.open, () => page.file.click()],
  ];
  for (const [button, action] of actions) {
    button.addEventListener("click", (event) => {
      action();
      // Con el ratón, el foco vuelve al juego para que Enter sea Start.
      if (event.detail > 0 && game) page.stage.focus({ preventScroll: true });
    });
  }
  page.options.addEventListener("click", () => setMenu(!document.body.classList.contains("menu-open")));
  addEventListener("pointerdown", (event) => {
    const { target } = event;
    if (target instanceof Node && !page.menu.contains(target) && !page.options.contains(target)) setMenu(false);
  });
  addEventListener("keydown", (event) => {
    if (event.code !== "Escape" || !document.body.classList.contains("menu-open")) return;
    setMenu(false);
    page.options.focus();
  });
  // Rebobinar dura lo que se mantenga, con el ratón, el dedo o el teclado.
  page.rewind.addEventListener("pointerdown", (event) => {
    page.rewind.setPointerCapture(event.pointerId);
    setRewinding(true);
  });
  for (const end of ["pointerup", "pointercancel", "lostpointercapture"]) {
    page.rewind.addEventListener(end, () => setRewinding(false));
  }
  const holds = (event: KeyboardEvent) =>
    !(event.target instanceof HTMLInputElement) &&
    (event.code === "KeyR" || (event.target === page.rewind && ["Enter", "Space"].includes(event.code)));
  addEventListener("keydown", (event) => {
    if (holds(event) && !event.ctrlKey && !event.metaKey) setRewinding(true);
  });
  addEventListener("keyup", (event) => {
    if (holds(event)) setRewinding(false);
  });
  addEventListener("blur", () => setRewinding(false));
  page.fullscreen.hidden = !document.fullscreenEnabled;
  page.file.addEventListener("change", () => {
    void openFile(page.file.files?.[0]);
    // Para poder elegir dos veces seguidas el mismo.
    page.file.value = "";
  });

  listenToKeyboard(input, {
    KeyP: togglePause,
    KeyM: toggleMute,
    KeyG: () => void saveState(),
    KeyV: () => void loadState(),
    KeyC: () => screen.nextPalette(),
    KeyD: toggleInside,
  });
  listenToTouch(page.touch, input);
  // Start también sirve para empezar.
  page.touch.querySelector("[data-button=start]")?.addEventListener("click", () => {
    if (!game) page.play.click();
  });
  addEventListener("keydown", (event) => {
    if (event.code !== "Enter" || game || event.repeat) return;
    if (!(event.target instanceof Element && event.target.closest("a, button"))) page.play.click();
  });

  addEventListener("dragover", (event) => {
    event.preventDefault();
    document.body.classList.add("dropping");
  });
  addEventListener("dragleave", (event) => {
    if (!event.relatedTarget) document.body.classList.remove("dropping");
  });
  addEventListener("drop", (event) => {
    event.preventDefault();
    document.body.classList.remove("dropping");
    void openFile(event.dataTransfer?.files[0]);
  });

  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      input.release("keyboard");
      input.release("touch");
      // Puede que no se vuelva: es la última ocasión segura de guardar.
      game?.battery?.flush().catch(() => {});
    } else {
      speaker?.wake();
      clock = new FrameClock(performance.now());
    }
  });
  setInterval(() => {
    game?.battery?.check().catch((error) => say(`No se puede guardar la partida: ${describe(error)}`, true));
  }, CHECK_INTERVAL);
}

async function prepare(): Promise<void> {
  const [, response] = await Promise.all([
    init({ module_or_path: wasmUrl }),
    fetch(`${import.meta.env.BASE_URL}tobu.gb`),
  ]);
  if (!response.ok) throw new Error(`el juego no se ha descargado (${response.status})`);
  const rom = new Uint8Array(await response.arrayBuffer());
  if (showsConsole.matches && !reducedMotion.matches) demo = new Console(rom, 48_000);
  page.playLabel.textContent = "Jugar";
  say("Pulsa Start para jugar");
  page.play.disabled = false;
  page.play.addEventListener("click", () => {
    page.play.disabled = true;
    start(rom, "Tobu Tobu Girl").catch((error) => {
      page.play.disabled = false;
      say(`No se puede empezar: ${describe(error)}`, true);
    });
  });
}

listen();
requestAnimationFrame(loop);
prepare().catch((error) => {
  page.playLabel.textContent = "No se ha podido cargar";
  say(`Algo ha fallado: ${describe(error)}. Prueba a recargar la página.`, true);
});
