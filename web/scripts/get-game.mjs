// Trae el juego de muestra, que no se guarda en el repositorio, y comprueba que
// es exactamente el que tiene que ser.
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const SOURCE = "https://raw.githubusercontent.com/gbdev/database/master/entries/tobutobugirl/tobu.gb";
const SHA256 = "5d3871cae77db2287807e8914fd21f76203e73aa3fec20955489d45cb4571d8f";
const target = fileURLToPath(new URL("../public/tobu.gb", import.meta.url));

const isRight = (bytes) => createHash("sha256").update(bytes).digest("hex") === SHA256;

if (!existsSync(target) || !isRight(readFileSync(target))) {
  const response = await fetch(SOURCE);
  if (!response.ok) throw new Error(`No se puede descargar Tobu Tobu Girl: ${response.status}`);
  const rom = Buffer.from(await response.arrayBuffer());
  if (!isRight(rom)) throw new Error("La ROM descargada no es la esperada: no se usa.");
  mkdirSync(new URL("../public/", import.meta.url), { recursive: true });
  writeFileSync(target, rom);
}
