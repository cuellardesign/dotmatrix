/** Sonido que se tiene de reserva, en segundos. */
const MARGIN = 0.07;
/** Cuánto se estira o encoge el sonido para mantenerla: no se nota al oído. */
const MAX_ADJUST = 0.005;
/** Lo que puede cambiar el volumen por muestra, para que no chasquee. */
const FADE = 0.002;
/** Lo que queda del último valor en cada muestra cuando se acaba el sonido. */
const DECAY = 0.99;

/**
 * Cola entre el juego, que produce sonido por imágenes, y el navegador, que lo
 * pide a su ritmo. Hace lo mismo que `SoundBuffer` en el escritorio.
 */
export class SoundQueue {
  muted = false;
  readonly #samples: Float32Array;
  readonly #capacity: number;
  readonly #target: number;
  #start = 0;
  #length = 0;
  #playing = false;
  #volume = 1;
  #left = 0;
  #right = 0;

  constructor(sampleRate: number) {
    this.#target = Math.floor(sampleRate * MARGIN);
    this.#capacity = 8 * this.#target;
    this.#samples = new Float32Array(this.#capacity * 2);
  }

  /** Muestras en espera. */
  get length(): number {
    return this.#length;
  }

  /** A qué velocidad convertir lo siguiente: algo más de 1 si sobra reserva. */
  get speed(): number {
    const excess = this.#length / this.#target - 1;
    return 1 + Math.max(-1, Math.min(1, excess)) * MAX_ADJUST;
  }

  /** Añade sonido, izquierda y derecha alternadas. Lo que no cabe se pierde. */
  push(interleaved: Float32Array): void {
    const count = Math.min(interleaved.length / 2, this.#capacity - this.#length);
    for (let i = 0; i < count; i++) {
      const slot = ((this.#start + this.#length + i) % this.#capacity) * 2;
      this.#samples[slot] = interleaved[i * 2];
      this.#samples[slot + 1] = interleaved[i * 2 + 1];
    }
    this.#length += count;
  }

  /** Rellena un bloque, con una lista por altavoz. */
  fill(channels: Float32Array[]): void {
    const [first, second] = channels;
    if (!first) return;
    if (this.#length >= this.#target) this.#playing = true;
    for (let i = 0; i < first.length; i++) {
      if (this.#playing && this.#length > 0) {
        this.#left = this.#samples[this.#start * 2];
        this.#right = this.#samples[this.#start * 2 + 1];
        this.#start = (this.#start + 1) % this.#capacity;
        this.#length--;
      } else {
        this.#playing = false;
        this.#left *= DECAY;
        this.#right *= DECAY;
      }
      const goal = this.muted ? 0 : 1;
      this.#volume += Math.max(-FADE, Math.min(FADE, goal - this.#volume));
      if (second) {
        first[i] = this.#left * this.#volume;
        second[i] = this.#right * this.#volume;
      } else {
        first[i] = ((this.#left + this.#right) / 2) * this.#volume;
      }
    }
  }
}
