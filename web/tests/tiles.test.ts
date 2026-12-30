import assert from "node:assert/strict";
import { test } from "node:test";
import { parseAddress, shadesOf, tileAddress, tilePixels } from "../src/tiles.ts";

test("una pieza se lee con dos bits por punto", () => {
  const memory = new Uint8Array(0x10000);
  memory.set([0b1000_0001, 0b0000_0011], 0x8010);
  const pixels = tilePixels(memory, 0x8010);
  assert.deepEqual([...pixels.slice(0, 8)], [1, 0, 0, 0, 0, 0, 2, 3]);
  assert.equal(pixels.length, 64);
});

test("el fondo puede numerar las piezas de dos maneras", () => {
  assert.equal(tileAddress(0x10, 0xff), 0x8ff0);
  assert.equal(tileAddress(0x00, 0x00), 0x9000);
  assert.equal(tileAddress(0x00, 0xff), 0x8ff0);
});

test("una paleta son cuatro tonos en un byte", () => {
  assert.deepEqual(shadesOf(0b11_10_01_00), [0, 1, 2, 3]);
  assert.deepEqual(shadesOf(0b00_01_10_11), [3, 2, 1, 0]);
});

test("las direcciones se escriben en hexadecimal", () => {
  assert.equal(parseAddress(" c0A0 "), 0xc0a0);
  assert.equal(parseAddress("$FF44"), 0xff44);
  assert.equal(parseAddress("0x150"), 0x150);
  assert.equal(parseAddress(""), undefined);
  assert.throws(() => parseAddress("12345"), /hexadecimal/);
  assert.throws(() => parseAddress("hola"), /hexadecimal/);
});
