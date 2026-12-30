/** Lo que hace falta de la consola para guardar su partida. */
interface Cartridge {
  batteryRam(): Uint8Array | undefined;
  battery(): Uint8Array | undefined;
}

/** Comprobaciones con cambios tras las que se guarda aunque se siga escribiendo. */
const MAX_WAIT = 5;
/** Fallos seguidos antes de avisar. */
const FAILURES_TO_REPORT = 3;

const same = (a: Uint8Array, b: Uint8Array) =>
  a.length === b.length && a.every((byte, i) => byte === b[i]);

/** Guarda sola la partida del cartucho, como `BatteryFile` en el escritorio. */
export class BatteryKeeper {
  readonly #cartridge: Cartridge;
  readonly #write: (bytes: Uint8Array) => Promise<void>;
  #saved: Uint8Array;
  #seen: Uint8Array;
  #waiting = 0;
  #failures = 0;

  constructor(cartridge: Cartridge, write: (bytes: Uint8Array) => Promise<void>) {
    this.#cartridge = cartridge;
    this.#write = write;
    this.#saved = this.#seen = cartridge.batteryRam() ?? new Uint8Array();
  }

  /** Hay que llamarla cada segundo. Si no se puede guardar, avisa una vez. */
  async check(): Promise<void> {
    const ram = this.#cartridge.batteryRam();
    if (!ram) return;
    if (same(ram, this.#saved)) {
      this.#waiting = 0;
      return;
    }
    this.#waiting++;
    const settled = same(ram, this.#seen);
    this.#seen = ram;
    if (!settled && this.#waiting < MAX_WAIT) return;
    try {
      await this.#save(ram);
      this.#failures = 0;
    } catch (error) {
      this.#failures++;
      if (this.#failures === FAILURES_TO_REPORT) throw error;
    }
  }

  /** Al irse o cambiar de juego: guarda sin esperar. */
  async flush(): Promise<void> {
    const ram = this.#cartridge.batteryRam();
    if (!ram) return;
    // Con reloj hay que apuntar la hora aunque la partida no haya cambiado.
    const hasClock = (this.#cartridge.battery()?.length ?? 0) > ram.length;
    if (hasClock || !same(ram, this.#saved)) await this.#save(ram);
  }

  async #save(ram: Uint8Array): Promise<void> {
    const battery = this.#cartridge.battery();
    if (!battery) return;
    await this.#write(battery);
    this.#saved = ram;
    this.#waiting = 0;
  }
}
