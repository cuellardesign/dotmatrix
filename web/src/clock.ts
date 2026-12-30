/** Lo que dura una imagen de la consola: 70.224 ciclos a 4,19 MHz. */
const PERIOD = (154 * 456 * 1000) / 4_194_304;
/** Imágenes que se recuperan de golpe si el navegador se retrasa. */
const MAX_CATCH_UP = 4;

/** Marca cuándo toca cada imagen: 59,73 por segundo en cualquier pantalla. */
export class FrameClock {
  #next: number;

  constructor(now: number) {
    this.#next = now + PERIOD;
  }

  /** Imágenes que ya deberían haberse emulado. */
  due(now: number): number {
    let frames = 0;
    while (this.#next <= now) {
      if (frames === MAX_CATCH_UP) {
        this.#next = now + PERIOD;
        break;
      }
      this.#next += PERIOD;
      frames++;
    }
    return frames;
  }
}
