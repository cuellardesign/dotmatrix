/** Letras de 5 × 7 puntos, fila a fila. */
const LETTERS: Record<string, string[]> = {
  D: ["11110", "10001", "10001", "10001", "10001", "10001", "11110"],
  o: ["00000", "00000", "01110", "10001", "10001", "10001", "01110"],
  t: ["01000", "01000", "11100", "01000", "01000", "01001", "00110"],
  m: ["00000", "00000", "11010", "10101", "10101", "10101", "10101"],
  a: ["00000", "00000", "01110", "00001", "01111", "10001", "01111"],
  r: ["00000", "00000", "10110", "11001", "10000", "10000", "10000"],
  i: ["00100", "00000", "01100", "00100", "00100", "00100", "01110"],
  x: ["00000", "00000", "10001", "01010", "00100", "01010", "10001"],
};
const LINES = ["Dot", "mat", "rix"];
const COLUMNS = 19;
const ROWS = 25;

const HOLE = 0.08;
const DOT = 0.43;
const LOUDEST = 0.68;
/** El juego casi nunca pasa de un cuarto del volumen máximo. */
const GAIN = 6;

/**
 * El altavoz: sus agujeros escriben el nombre y se abren con el sonido, que
 * recorre las columnas de izquierda a derecha.
 */
export class NameSpeaker {
  readonly #columns: SVGCircleElement[][] = Array.from({ length: COLUMNS }, () => []);
  readonly #levels = new Array<number>(COLUMNS).fill(0);

  constructor(svg: SVGElement) {
    svg.setAttribute("viewBox", `0 0 ${COLUMNS} ${ROWS}`);
    for (let y = 0; y < ROWS; y++) {
      for (let x = 0; x < COLUMNS; x++) {
        const letter = LINES[Math.floor((y - 1) / 8)]?.[Math.floor((x - 1) / 6)];
        const isDot = letter !== undefined && LETTERS[letter][(y - 1) % 8]?.[(x - 1) % 6] === "1";
        const circle = document.createElementNS("http://www.w3.org/2000/svg", "circle");
        circle.setAttribute("cx", String(x + 0.5));
        circle.setAttribute("cy", String(y + 0.5));
        circle.setAttribute("r", String(isDot ? DOT : HOLE));
        svg.append(circle);
        if (isDot) this.#columns[x].push(circle);
      }
    }
  }

  /** Añade el volumen de la última imagen. Sin sonido, los puntos vuelven a su tamaño. */
  push(samples?: Float32Array): void {
    let energy = 0;
    samples?.forEach((sample) => (energy += sample * sample));
    const level = samples?.length ? Math.min(1, Math.sqrt(energy / samples.length) * GAIN) : 0;
    if (level === 0 && this.#levels.every((old) => old === 0)) return;
    this.#levels.pop();
    this.#levels.unshift(level);
    this.#levels.forEach((value, x) => {
      const radius = (DOT + (LOUDEST - DOT) * value).toFixed(3);
      for (const circle of this.#columns[x]) circle.setAttribute("r", radius);
    });
  }
}
