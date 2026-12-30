import assert from "node:assert/strict";
import { test } from "node:test";
import { BatteryKeeper } from "../src/battery.ts";

function setup() {
  const written: number[] = [];
  const game = { ram: Uint8Array.of(0) as Uint8Array | undefined, clock: false };
  let fails = false;
  const keeper = new BatteryKeeper(
    {
      batteryRam: () => game.ram?.slice(),
      battery: () => game.ram && Uint8Array.of(...game.ram, ...(game.clock ? [9] : [])),
    },
    async (bytes) => {
      if (fails) throw new Error("sin sitio");
      written.push(bytes[0]);
    },
  );
  return { written, game, keeper, fail: (value: boolean) => (fails = value) };
}

test("guarda cuando el juego deja de escribir", async () => {
  const { written, game, keeper } = setup();
  await keeper.check();
  assert.deepEqual(written, []);
  game.ram = Uint8Array.of(7);
  await keeper.check();
  assert.deepEqual(written, [], "puede estar a medio escribir");
  await keeper.check();
  await keeper.check();
  assert.deepEqual(written, [7]);
});

test("si el juego no para de escribir, guarda igual", async () => {
  const { written, game, keeper } = setup();
  for (let i = 1; i <= 5; i++) {
    game.ram = Uint8Array.of(i);
    await keeper.check();
  }
  assert.deepEqual(written, [5]);
});

test("al irse guarda al momento, y con reloj aunque no haya cambios", async () => {
  const { written, game, keeper } = setup();
  await keeper.flush();
  assert.deepEqual(written, []);
  game.ram = Uint8Array.of(3);
  await keeper.flush();
  game.clock = true;
  await keeper.flush();
  assert.deepEqual(written, [3, 3]);
});

test("un fallo se avisa una vez y se sigue intentando", async () => {
  const { written, game, keeper, fail } = setup();
  game.ram = Uint8Array.of(4);
  fail(true);
  let errors = 0;
  for (let i = 0; i < 10; i++) await keeper.check().catch(() => errors++);
  assert.equal(errors, 1);
  fail(false);
  await keeper.check();
  assert.deepEqual(written, [4]);
});

test("un cartucho sin pila no guarda nada", async () => {
  const { written, game, keeper } = setup();
  game.ram = undefined;
  await keeper.check();
  await keeper.flush();
  assert.deepEqual(written, []);
});
