import assert from "node:assert/strict";
import { test } from "node:test";
import { FrameClock } from "../src/clock.ts";

for (const hz of [60, 90, 144]) {
  test(`va a la velocidad original en una pantalla de ${hz} Hz`, () => {
    const clock = new FrameClock(0);
    let frames = 0;
    for (let i = 1; i <= hz * 10; i++) frames += clock.due((i * 1000) / hz);
    assert.equal(frames, 597);
  });
}

test("no se acelera tras una parada larga", () => {
  const clock = new FrameClock(0);
  assert.ok(clock.due(60_000) <= 4);
  assert.equal(clock.due(60_000), 0);
});
