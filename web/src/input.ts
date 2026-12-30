/** Mismo orden que `BUTTONS` en `crates/web/src/lib.rs`. */
export const BUTTONS = ["right", "left", "up", "down", "a", "b", "select", "start"] as const;
export type Button = (typeof BUTTONS)[number];
export type Source = "keyboard" | "touch" | "gamepad";

export const DIRECTIONS: readonly Button[] = ["right", "left", "up", "down"];

/** Botones pulsados desde cada sitio. Uno sigue pulsado mientras lo mantenga alguno. */
export class Input {
  readonly #held: Record<Source, Set<Button>> = {
    keyboard: new Set(),
    touch: new Set(),
    gamepad: new Set(),
  };
  readonly #changed: (button: Button, pressed: boolean) => void;

  constructor(changed: (button: Button, pressed: boolean) => void) {
    this.#changed = changed;
  }

  #isHeld(button: Button): boolean {
    return Object.values(this.#held).some((held) => held.has(button));
  }

  held(): Button[] {
    return BUTTONS.filter((button) => this.#isHeld(button));
  }

  set(source: Source, button: Button, pressed: boolean): void {
    const before = this.#isHeld(button);
    if (pressed) this.#held[source].add(button);
    else this.#held[source].delete(button);
    if (this.#isHeld(button) !== before) this.#changed(button, pressed);
  }

  /** De los botones de `group`, deja pulsados solo los de `pressed`. */
  replace(source: Source, pressed: readonly Button[], group: readonly Button[]): void {
    const released = group.filter((button) => !pressed.includes(button));
    for (const button of released) this.set(source, button, false);
    for (const button of pressed) this.set(source, button, true);
  }

  release(source: Source): void {
    for (const button of [...this.#held[source]]) this.set(source, button, false);
  }
}

/** Radio del centro de la cruceta que no cuenta. */
const DEAD_ZONE = 0.2;
/** Seno de 22,5 grados: reparte el círculo en ocho partes iguales. */
const DIAGONAL = 0.383;

/**
 * Direcciones que corresponden a un punto de la cruceta, medido desde su centro
 * y en radios. La `y` crece hacia abajo.
 */
export function directionsAt(x: number, y: number): Button[] {
  const distance = Math.hypot(x, y);
  if (distance < DEAD_ZONE) return [];
  const directions: Button[] = [];
  if (Math.abs(x) / distance > DIAGONAL) directions.push(x > 0 ? "right" : "left");
  if (Math.abs(y) / distance > DIAGONAL) directions.push(y > 0 ? "down" : "up");
  return directions;
}
