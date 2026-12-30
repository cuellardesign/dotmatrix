export const WIDTH = 160;
export const HEIGHT = 144;

/** Del tono más claro al más oscuro. */
const PALETTES = [
  [0xc4cfa1, 0x8b956d, 0x4d533c, 0x1f1f1f],
  [0xffffff, 0xaaaaaa, 0x555555, 0x000000],
];

/** Cuándo se dibuja la consola entera: la misma condición que en `style.css`. */
export const showsConsole = matchMedia("(min-width: 800px) and (pointer: fine)");
/** Lo que mide la consola en píxeles del juego, y lo que ocupa lo demás en la ventana. */
const CONSOLE = { width: 188, height: 228, marginX: 400, marginY: 24 };

/** La pantalla: píxeles cuadrados y siempre de tamaño entero. */
export class Screen {
  readonly #canvas: HTMLCanvasElement;
  readonly #context: CanvasRenderingContext2D;
  readonly #image = new ImageData(WIDTH, HEIGHT);
  #palette = 0;
  #frame = new Uint8Array(WIDTH * HEIGHT);

  constructor(canvas: HTMLCanvasElement) {
    const context = canvas.getContext("2d", { alpha: false });
    if (!context) throw new Error("este navegador no puede dibujar la pantalla");
    this.#canvas = canvas;
    this.#context = context;
    new ResizeObserver(() => this.#fit()).observe(canvas.parentElement!);
    addEventListener("resize", () => this.#fit());
    this.#fit();
    this.draw(this.#frame);
  }

  /** Ocupa lo que quepa sin partir ningún píxel. */
  #fit(): void {
    const density = devicePixelRatio;
    let scale: number;
    if (showsConsole.matches) {
      // La consola crece con la pantalla, no al revés.
      const fits = Math.min(
        (document.documentElement.clientWidth * (this.#isBeside() ? 0.42 : 1) - (this.#isBeside() ? 32 : CONSOLE.marginX)) / CONSOLE.width,
        (innerHeight - (this.#isBeside() ? 130 : CONSOLE.marginY)) / CONSOLE.height,
      );
      scale = Math.max(2, Math.floor(fits * density) / density);
      document.documentElement.style.setProperty("--px", `${scale}px`);
    } else {
      const { clientWidth, clientHeight } = this.#canvas.parentElement!;
      const fits = Math.min(clientWidth / WIDTH, clientHeight / HEIGHT);
      scale = Math.max(1, Math.floor(fits * density)) / density;
    }
    this.#canvas.style.width = `${WIDTH * scale}px`;
    this.#canvas.style.height = `${HEIGHT * scale}px`;
  }

  /** Con los paneles al lado, la consola cede sitio. La misma condición está en `debugger.css`. */
  #isBeside(): boolean {
    return document.body.classList.contains("debugging") && innerWidth >= 1200;
  }

  /** Vuelve a medir, al abrir o cerrar los paneles. */
  resize(): void {
    this.#fit();
  }

  /** Con `line`, marca la línea que se está dibujando. */
  draw(frame: Uint8Array<ArrayBuffer>, line = HEIGHT): void {
    this.#frame = frame;
    const palette = PALETTES[this.#palette];
    const { data } = this.#image;
    frame.forEach((shade, i) => {
      const color = palette[shade];
      data[i * 4] = color >> 16;
      data[i * 4 + 1] = (color >> 8) & 0xff;
      data[i * 4 + 2] = color & 0xff;
      data[i * 4 + 3] = 0xff;
    });
    this.#context.putImageData(this.#image, 0, 0);
    if (line < HEIGHT) {
      this.#context.fillStyle = "#ff6512";
      this.#context.fillRect(0, line, WIDTH, 1);
    }
  }

  nextPalette(): void {
    this.#palette = (this.#palette + 1) % PALETTES.length;
    this.draw(this.#frame);
  }
}
