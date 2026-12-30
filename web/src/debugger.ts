import { parseAddress, shadesOf, TILE, tileAddress, tilePixels } from "./tiles.ts";
import type { Console } from "./wasm/dotmatrix_web.js";

const LCDC = 0xff40;
const SCROLL_Y = 0xff42;
const SCROLL_X = 0xff43;
const BACKGROUND_PALETTE = 0xff47;
const SPRITE_TABLE = 0xfe00;
const INSTRUCTIONS = 12;
/** Repintar todos los paneles en cada imagen no se aprecia y gasta. */
const REFRESH_EVERY = 4;
/** Lo que queda de una zona iluminada en cada repintado. */
const COOLING = 0.86;

const SHADES = [0xc4cfa1, 0x8b956d, 0x4d533c, 0x1f1f1f];
const HOT = 0xff8a3d;
const REGISTER_NAMES = ["AF", "BC", "DE", "HL", "SP", "PC"];
const FLAGS: [string, number][] = [
  ["Z", 0x80],
  ["N", 0x40],
  ["H", 0x20],
  ["C", 0x10],
];

const hex = (value: number, digits: number) => value.toString(16).toUpperCase().padStart(digits, "0");
const find = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

/** Un lienzo pequeño que se pinta punto a punto. */
class Picture {
  readonly canvas: HTMLCanvasElement;
  readonly context: CanvasRenderingContext2D;
  readonly #image: ImageData;

  constructor(id: string) {
    this.canvas = find<HTMLCanvasElement>(id);
    this.context = this.canvas.getContext("2d")!;
    this.#image = this.context.createImageData(this.canvas.width, this.canvas.height);
  }

  clear(): void {
    this.#image.data.fill(0);
  }

  set(x: number, y: number, color: number, alpha = 255): void {
    const at = (y * this.canvas.width + x) * 4;
    this.#image.data[at] = color >> 16;
    this.#image.data[at + 1] = (color >> 8) & 0xff;
    this.#image.data[at + 2] = color & 0xff;
    this.#image.data[at + 3] = alpha;
  }

  show(): void {
    this.context.putImageData(this.#image, 0, 0);
  }
}

/** Mezcla dos colores: 0 es el primero y 1 el segundo. */
function mix(from: number, to: number, amount: number): number {
  const channel = (shift: number) => {
    const start = (from >> shift) & 0xff;
    return Math.round(start + (((to >> shift) & 0xff) - start) * amount) << shift;
  };
  return channel(16) | channel(8) | channel(0);
}

interface Hooks {
  /** La consola que está en marcha, si la hay. */
  console(): Console | undefined;
  /** Se ha movido a mano: hay que pausar y volver a pintar la pantalla. */
  moved(): void;
  say(text: string, isError?: boolean): void;
}

/** Enseña la consola por dentro. Solo mira: el juego va igual con él abierto. */
export class Debugger {
  readonly #hooks: Hooks;
  readonly #memoryMap = new Picture("memory-map");
  readonly #tiles = new Picture("tiles");
  readonly #background = new Picture("background");
  readonly #sprites = new Picture("sprites");
  readonly #heat = new Float32Array(0x10000);
  #memory: Uint8Array | undefined;
  #registers: Uint16Array | undefined;
  #countdown = 0;

  constructor(hooks: Hooks) {
    this.#hooks = hooks;
    this.#listen();
  }

  get isOpen(): boolean {
    return document.body.classList.contains("debugging");
  }

  toggle(): void {
    document.body.classList.toggle("debugging");
    this.forget();
    this.refresh();
  }

  /** Al cambiar de juego, lo anterior no sirve para comparar. */
  forget(): void {
    this.#memory = this.#registers = undefined;
    this.#heat.fill(0);
    this.#countdown = 0;
  }

  /** Vuelve a poner las paradas en una consola recién encendida. */
  applyStops(): void {
    for (const id of ["breakpoint", "watch"]) this.#setStop(id);
  }

  /** Se llama en cada imagen mientras el juego anda. */
  tick(): void {
    if (this.isOpen && --this.#countdown <= 0) this.refresh();
  }

  refresh(): void {
    const console = this.#hooks.console();
    if (!this.isOpen || !console) return;
    this.#countdown = REFRESH_EVERY;
    const memory = console.memory();
    this.#showRegisters(console.registers());
    this.#showInstructions(console.instructions(INSTRUCTIONS));
    this.#showMemory(memory);
    this.#showTiles(memory);
    this.#showBackground(memory);
    this.#showSprites(memory);
    this.#showPalettes(memory);
    this.#memory = memory;
  }

  #listen(): void {
    const move = (id: string, action: (console: Console) => void) =>
      find(id).addEventListener("click", () => {
        const console = this.#hooks.console();
        if (!console) return;
        action(console);
        this.#hooks.moved();
      });
    move("step", (console) => console.step());
    move("step-line", (console) => console.stepLine());
    move("step-frame", (console) => console.runFrame(1));

    for (const id of ["breakpoint", "watch"]) {
      find(id).addEventListener("change", () => this.#setStop(id));
    }

    const describe = (event: PointerEvent) => {
      const box = this.#memoryMap.canvas.getBoundingClientRect();
      const part = (value: number) => Math.min(255, Math.max(0, Math.floor(value * 256)));
      return (part((event.clientY - box.top) / box.height) << 8) | part((event.clientX - box.left) / box.width);
    };
    this.#memoryMap.canvas.addEventListener("pointermove", (event) => {
      const address = describe(event);
      find("memory-value").textContent = `${hex(address, 4)} vale ${hex(this.#memory?.[address] ?? 0, 2)}`;
    });
    this.#memoryMap.canvas.addEventListener("click", (event) => {
      find<HTMLInputElement>("watch").value = hex(describe(event as PointerEvent), 4);
      this.#setStop("watch");
    });
  }

  #setStop(id: string): void {
    const field = find<HTMLInputElement>(id);
    try {
      const address = parseAddress(field.value);
      field.setCustomValidity("");
      const console = this.#hooks.console();
      if (id === "watch") console?.setWatch(address);
      else console?.setBreakpoint(address);
    } catch (error) {
      field.setCustomValidity((error as Error).message);
      field.reportValidity();
    }
  }

  #showRegisters(registers: Uint16Array): void {
    const old = this.#registers;
    this.#registers = registers;
    find("registers").replaceChildren(
      ...REGISTER_NAMES.map((name, i) => {
        const item = document.createElement("div");
        const label = document.createElement("dt");
        const value = document.createElement("dd");
        label.textContent = name;
        value.textContent = hex(registers[i], 4);
        value.classList.toggle("changed", old !== undefined && old[i] !== registers[i]);
        item.append(label, value);
        return item;
      }),
    );
    find("flags").replaceChildren(
      ...FLAGS.map(([name, bit]) => {
        const flag = document.createElement("span");
        flag.textContent = name;
        flag.classList.toggle("on", (registers[0] & bit) !== 0);
        return flag;
      }),
    );
  }

  #showInstructions(lines: string[]): void {
    find("instructions").replaceChildren(
      ...lines.map((line) => {
        const item = document.createElement("li");
        const address = document.createElement("span");
        address.textContent = line.slice(0, 4);
        item.append(address, line.slice(4));
        return item;
      }),
    );
  }

  #showMemory(memory: Uint8Array): void {
    const old = this.#memory;
    memory.forEach((value, address) => {
      let heat = this.#heat[address] * COOLING;
      if (old && old[address] !== value) heat = 1;
      this.#heat[address] = heat < 0.02 ? 0 : heat;
      const base = mix(0x24143a, 0x8a76ac, value / 255);
      this.#memoryMap.set(address & 0xff, address >> 8, heat > 0 ? mix(base, HOT, heat) : base);
    });
    this.#memoryMap.show();
  }

  #showTiles(memory: Uint8Array): void {
    const perRow = this.#tiles.canvas.width / TILE;
    for (let tile = 0; tile < 384; tile++) {
      const left = (tile % perRow) * TILE;
      const top = Math.floor(tile / perRow) * TILE;
      tilePixels(memory, 0x8000 + tile * 16).forEach((shade, i) => {
        this.#tiles.set(left + (i % TILE), top + Math.floor(i / TILE), SHADES[shade]);
      });
    }
    this.#tiles.show();
  }

  #showBackground(memory: Uint8Array): void {
    const lcdc = memory[LCDC];
    const map = lcdc & 0x08 ? 0x9c00 : 0x9800;
    const shades = shadesOf(memory[BACKGROUND_PALETTE]);
    for (let cell = 0; cell < 32 * 32; cell++) {
      const left = (cell % 32) * TILE;
      const top = Math.floor(cell / 32) * TILE;
      tilePixels(memory, tileAddress(lcdc, memory[map + cell])).forEach((shade, i) => {
        this.#background.set(left + (i % TILE), top + Math.floor(i / TILE), SHADES[shades[shade]]);
      });
    }
    this.#background.show();
    // El trozo que se ve en la pantalla. Al salirse por un lado, entra por el otro.
    const { context } = this.#background;
    context.strokeStyle = "#ff6512";
    context.lineWidth = 3;
    for (const x of [0, -256]) {
      for (const y of [0, -256]) {
        context.strokeRect(memory[SCROLL_X] + x + 0.5, memory[SCROLL_Y] + y + 0.5, 159, 143);
      }
    }
  }

  #showSprites(memory: Uint8Array): void {
    const isTall = (memory[LCDC] & 0x04) !== 0;
    this.#sprites.clear();
    for (let sprite = 0; sprite < 40; sprite++) {
      const [y, x, tile, flags] = memory.subarray(SPRITE_TABLE + sprite * 4);
      const shades = shadesOf(memory[flags & 0x10 ? 0xff49 : 0xff48]);
      const height = isTall ? 16 : 8;
      const isVisible = x > 0 && x < 168 && y + height > 16 && y < 160;
      const first = 0x8000 + (isTall ? tile & 0xfe : tile) * 16;
      const left = (sprite % 10) * 10 + 1;
      const top = Math.floor(sprite / 10) * 18 + 1;
      for (let half = 0; half < height / TILE; half++) {
        tilePixels(memory, first + half * 16).forEach((shade, i) => {
          if (shade === 0) return;
          const column = flags & 0x20 ? 7 - (i % TILE) : i % TILE;
          const row = half * TILE + Math.floor(i / TILE);
          const flipped = flags & 0x40 ? height - 1 - row : row;
          this.#sprites.set(left + column, top + flipped, SHADES[shades[shade]], isVisible ? 255 : 50);
        });
      }
    }
    this.#sprites.show();
  }

  #showPalettes(memory: Uint8Array): void {
    document.querySelectorAll<HTMLElement>("[data-palette]").forEach((row) => {
      const shades = shadesOf(memory[parseInt(row.dataset.palette!, 16)]);
      row.replaceChildren(
        ...shades.map((shade) => {
          const swatch = document.createElement("i");
          swatch.style.background = `#${hex(SHADES[shade], 6)}`;
          return swatch;
        }),
      );
    });
  }
}
