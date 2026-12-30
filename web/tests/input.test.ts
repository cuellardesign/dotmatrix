import assert from "node:assert/strict";
import { test } from "node:test";
import { Input, directionsAt, type Button } from "../src/input.ts";

test("un botón pulsado desde dos sitios se suelta una sola vez", () => {
  const seen: [Button, boolean][] = [];
  const input = new Input((button, pressed) => seen.push([button, pressed]));
  input.set("keyboard", "a", true);
  input.set("gamepad", "a", true);
  input.set("keyboard", "a", false);
  assert.deepEqual(seen, [["a", true]]);
  input.set("gamepad", "a", false);
  assert.deepEqual(seen, [["a", true], ["a", false]]);
});

test("soltar un origen no toca los demás", () => {
  const input = new Input(() => {});
  input.set("keyboard", "left", true);
  input.set("touch", "b", true);
  input.release("keyboard");
  assert.deepEqual(input.held(), ["b"]);
});

test("cambiar de dirección sin levantar el dedo", () => {
  const seen: string[] = [];
  const input = new Input((button, pressed) => seen.push(`${pressed ? "+" : "-"}${button}`));
  input.replace("touch", ["left"], ["left", "right", "up", "down"]);
  input.replace("touch", ["left", "up"], ["left", "right", "up", "down"]);
  input.replace("touch", ["right"], ["left", "right", "up", "down"]);
  assert.deepEqual(seen, ["+left", "+up", "-left", "-up", "+right"]);
});

test("la cruceta táctil distingue ocho direcciones y un centro muerto", () => {
  assert.deepEqual(directionsAt(0.05, -0.05), []);
  assert.deepEqual(directionsAt(0.9, 0.1), ["right"]);
  assert.deepEqual(directionsAt(-0.9, -0.1), ["left"]);
  assert.deepEqual(directionsAt(0.1, -0.8), ["up"]);
  assert.deepEqual(directionsAt(0.6, 0.6), ["right", "down"]);
  // Aunque el dedo se salga del dibujo sigue contando.
  assert.deepEqual(directionsAt(0, 3), ["down"]);
});
