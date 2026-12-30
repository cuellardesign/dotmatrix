// El núcleo compilado para la web tiene que dar lo mismo que en el escritorio.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { PNG } from "pngjs";
import { BUTTONS, type Button } from "../src/input.ts";
import { Console, initSync } from "../src/wasm/dotmatrix_web.js";

const root = fileURLToPath(new URL("../../", import.meta.url));
const romPath = join(root, "web/public/tobu.gb");
const GRAYS = [0xff, 0xaa, 0x55, 0x00];

/** Botón, imagen en que se pulsa y cuánto dura. */
const PRESSES: [Button, string, number, number][] = [
  ["start", "start", 1700, 6],
  ["start", "start", 1900, 6],
  ["a", "a", 2100, 6],
  ["a", "a", 2300, 20],
  ["left", "izquierda", 2360, 40],
  ["b", "b", 2480, 10],
  ["right", "derecha", 2560, 70],
];

let rom: Uint8Array;
before(() => {
  initSync({ module: readFileSync(join(root, "web/src/wasm/dotmatrix_web_bg.wasm")) });
  rom = readFileSync(romPath);
});

function play(console: Console, from: number, to: number) {
  for (let frame = from; frame < to; frame++) {
    for (const [button, , start, length] of PRESSES) {
      if (frame === start) console.setButton(BUTTONS.indexOf(button), true);
      if (frame === start + length) console.setButton(BUTTONS.indexOf(button), false);
    }
    console.runFrame(1);
  }
}

test("la web y la herramienta de consola dan la misma imagen", () => {
  const folder = mkdtempSync(join(tmpdir(), "dotmatrix-"));
  const script = PRESSES.map(([, name, start, length]) => `${start}:${name}:${length}`).join(",");
  const console = new Console(rom, 48_000);
  let done = 0;
  for (const frames of [800, 1800, 2350, 2620]) {
    play(console, done, frames);
    done = frames;
    const capture = join(folder, `${frames}.png`);
    execFileSync("cargo", ["run", "-q", "--release", "-p", "dotmatrix-cli", "--", romPath, "--frames", `${frames}`, "--botones", script, "--captura", capture], { cwd: root });
    const { data } = PNG.sync.read(readFileSync(capture));
    const web = console.frame();
    assert.ok(new Set(web).size > 1, "la imagen no puede estar vacía");
    assert.ok(web.every((shade, i) => data[i * 4] === GRAYS[shade]), `distinta en la imagen ${frames}`);
  }
});

test("un estado guardado vuelve al mismo punto", () => {
  const console = new Console(rom, 48_000);
  play(console, 0, 300);
  const state = console.saveState();
  play(console, 300, 500);
  const later = console.saveState();
  console.loadState(state);
  play(console, 300, 500);
  assert.deepEqual(console.saveState(), later);
  assert.throws(() => console.loadState(Uint8Array.of(1, 2, 3)), /no es un estado/);
});

test("un archivo que no es un juego da un error claro", () => {
  assert.throws(() => new Console(Uint8Array.of(1, 2, 3), 48_000), /no es una ROM/);
});

test("rebobinar y volver a avanzar acaba en el mismo punto", () => {
  const console = new Console(rom, 48_000);
  play(console, 0, 300);
  const later = console.saveState();
  for (let i = 0; i < 100; i++) assert.ok(console.rewind());
  assert.notDeepEqual(console.saveState(), later);
  play(console, 200, 300);
  assert.deepEqual(console.saveState(), later);
});

test("mirar con el depurador no cambia el juego", () => {
  const [free, watched] = [new Console(rom, 48_000), new Console(rom, 48_000)];
  for (let i = 0; i < 200; i++) {
    free.runFrame(1);
    watched.runFrame(1);
    watched.memory();
    watched.instructions(12);
    watched.registers();
    watched.drawing();
  }
  assert.deepEqual(watched.saveState(), free.saveState());
});

test("se para donde se le dice y sigue después", () => {
  const console = new Console(rom, 48_000);
  play(console, 0, 60);
  // El vector de fin de imagen: el juego pasa por él en cada una.
  console.setBreakpoint(0x40);
  console.runFrame(1);
  console.runFrame(1);
  assert.ok(console.stopped);
  assert.equal(console.registers()[5], 0x40);
  assert.match(console.instructions(1)[0], /^0040 /);
  console.setBreakpoint(undefined);
  console.setWatch(0xff44);
  console.runFrame(1);
  assert.ok(console.stopped);
  console.setWatch(undefined);
  console.runFrame(1);
  assert.ok(!console.stopped);
});
