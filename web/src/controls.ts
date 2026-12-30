import { DIRECTIONS, directionsAt, type Button, type Input } from "./input.ts";

const KEYS: Record<string, Button> = {
  ArrowRight: "right",
  ArrowLeft: "left",
  ArrowUp: "up",
  ArrowDown: "down",
  KeyX: "a",
  KeyZ: "b",
  Enter: "start",
  Backspace: "select",
  ShiftRight: "select",
};

/** Con un botón de la página enfocado, estas teclas son para él. */
const isForPage = (event: KeyboardEvent) =>
  event.target instanceof Element && event.target.closest("a, button, input, summary") !== null;

export function listenToKeyboard(input: Input, shortcuts: Record<string, () => void>): void {
  addEventListener("keydown", (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    // Escribiendo en un campo, las letras son letras.
    if (event.target instanceof HTMLInputElement) return;
    const button = KEYS[event.code];
    if (button) {
      if (event.code === "Enter" && isForPage(event)) return;
      event.preventDefault();
      input.set("keyboard", button, true);
    } else if (!event.repeat) {
      shortcuts[event.code]?.();
    }
  });
  addEventListener("keyup", (event) => {
    const button = KEYS[event.code];
    if (button) input.set("keyboard", button, false);
  });
  // Al cambiar de ventana no llega la tecla que se suelta.
  addEventListener("blur", () => input.release("keyboard"));
}

/** Hunde el botón dibujado, se pulse desde donde se pulse. */
export function showButton(root: HTMLElement, button: Button, pressed: boolean): void {
  if (DIRECTIONS.includes(button)) root.querySelector("[data-pad]")?.classList.toggle(button, pressed);
  else root.querySelector(`[data-button=${button}]`)?.classList.toggle("pressed", pressed);
}

/** Botones táctiles, también con el ratón: `data-button` en cada uno y `data-pad` en la cruceta. */
export function listenToTouch(root: HTMLElement, input: Input): void {
  for (const element of root.querySelectorAll<HTMLElement>("[data-button]")) {
    const button = element.dataset.button as Button;
    const change = (pressed: boolean) => input.set("touch", button, pressed);
    element.addEventListener("pointerdown", (event) => {
      element.setPointerCapture(event.pointerId);
      change(true);
    });
    for (const end of ["pointerup", "pointercancel", "lostpointercapture"]) {
      element.addEventListener(end, () => change(false));
    }
  }

  const pad = root.querySelector<HTMLElement>("[data-pad]");
  if (pad) {
    let finger: number | undefined;
    const move = (pressed: Button[]) => input.replace("touch", pressed, DIRECTIONS);
    const follow = (event: PointerEvent) => {
      const box = pad.getBoundingClientRect();
      const x = (event.clientX - box.left) / (box.width / 2) - 1;
      const y = (event.clientY - box.top) / (box.height / 2) - 1;
      move(directionsAt(x, y));
    };
    pad.addEventListener("pointerdown", (event) => {
      if (finger !== undefined) return;
      finger = event.pointerId;
      pad.setPointerCapture(finger);
      follow(event);
    });
    pad.addEventListener("pointermove", (event) => {
      if (event.pointerId === finger) follow(event);
    });
    for (const end of ["pointerup", "pointercancel", "lostpointercapture"] as const) {
      pad.addEventListener(end, (event) => {
        if (event.pointerId !== finger) return;
        finger = undefined;
        move([]);
      });
    }
  }
  // Mantener pulsado abriría el menú del navegador.
  root.addEventListener("contextmenu", (event) => event.preventDefault());
}

/** Posición de cada botón en un mando estándar. */
const PAD_BUTTONS: [number, Button][] = [
  [0, "a"],
  [1, "b"],
  [2, "b"],
  [8, "select"],
  [9, "start"],
  [12, "up"],
  [13, "down"],
  [14, "left"],
  [15, "right"],
];
const STICK_THRESHOLD = 0.5;

/** Los mandos no avisan: hay que preguntarles en cada imagen. */
export function readGamepads(input: Input): void {
  const pressed = new Set<Button>();
  for (const gamepad of navigator.getGamepads?.() ?? []) {
    if (!gamepad) continue;
    for (const [index, button] of PAD_BUTTONS) {
      if (gamepad.buttons[index]?.pressed) pressed.add(button);
    }
    const [x = 0, y = 0] = gamepad.axes;
    if (x > STICK_THRESHOLD) pressed.add("right");
    if (x < -STICK_THRESHOLD) pressed.add("left");
    if (y > STICK_THRESHOLD) pressed.add("down");
    if (y < -STICK_THRESHOLD) pressed.add("up");
  }
  input.replace("gamepad", [...pressed], [...DIRECTIONS, "a", "b", "select", "start"]);
}
