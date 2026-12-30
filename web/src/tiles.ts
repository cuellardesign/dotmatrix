/** Lado de una pieza, en puntos. */
export const TILE = 8;

/** Tono de cada punto de una pieza: cada fila son dos bytes, un bit de cada uno. */
export function tilePixels(memory: Uint8Array, address: number): Uint8Array {
  return Uint8Array.from({ length: TILE * TILE }, (_, i) => {
    const row = address + Math.floor(i / TILE) * 2;
    const bit = 7 - (i % TILE);
    return ((memory[row] >> bit) & 1) | (((memory[row + 1] >> bit) & 1) << 1);
  });
}

/** Dónde está una pieza del fondo, según el modo que diga LCDC. */
export function tileAddress(lcdc: number, index: number): number {
  return lcdc & 0x10 ? 0x8000 + index * 16 : 0x9000 + ((index << 24) >> 24) * 16;
}

/** Los cuatro tonos de un registro de paleta. */
export const shadesOf = (register: number): number[] => [0, 2, 4, 6].map((shift) => (register >> shift) & 3);

/** Dirección escrita por una persona, o nada si está vacía. */
export function parseAddress(text: string): number | undefined {
  const digits = text.trim().replace(/^(\$|0x)/i, "");
  if (!digits) return undefined;
  if (!/^[0-9a-f]{1,4}$/i.test(digits)) throw new Error("Escribe hasta cuatro cifras en hexadecimal, como C0A0");
  return parseInt(digits, 16);
}
