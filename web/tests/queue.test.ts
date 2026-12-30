import assert from "node:assert/strict";
import { test } from "node:test";
import { SoundQueue } from "../src/queue.ts";

const RATE = 48_000;
/** Lo que pide el navegador de cada vez. */
const BLOCK = 128;

const tone = (frames: number, value = 0.5) => new Float32Array(frames * 2).fill(value);

function pull(queue: SoundQueue, frames: number): [Float32Array, Float32Array] {
  const output: [Float32Array, Float32Array] = [new Float32Array(frames), new Float32Array(frames)];
  queue.fill(output);
  return output;
}

const biggestJump = (samples: Float32Array) =>
  samples.reduce((jump, value, i) => Math.max(jump, i ? Math.abs(value - samples[i - 1]) : 0), 0);

test("espera a tener reserva antes de sonar", () => {
  const queue = new SoundQueue(RATE);
  queue.push(tone(100));
  assert.ok(pull(queue, BLOCK)[0].every((sample) => sample === 0));
  queue.push(tone(6000));
  assert.ok(pull(queue, BLOCK)[0].every((sample) => sample === 0.5));
});

test("si se acaba el sonido, se apaga sin chasquido", () => {
  const queue = new SoundQueue(RATE);
  queue.push(tone(6000));
  const [left] = pull(queue, 10_000);
  assert.ok(biggestJump(left) < 0.01);
  assert.ok(Math.abs(left.at(-1)!) < 0.001);
});

test("silenciar es suave y completo", () => {
  const queue = new SoundQueue(RATE);
  queue.push(tone(9000));
  pull(queue, BLOCK);
  queue.muted = true;
  const [left] = pull(queue, 4000);
  assert.ok(left[0] > 0.4 && biggestJump(left) < 0.01);
  assert.equal(left.at(-1), 0);
});

test("no mezcla los lados, y con un solo altavoz los junta", () => {
  const queue = new SoundQueue(RATE);
  queue.push(Float32Array.from({ length: 12_000 }, (_, i) => (i % 2 ? 0.25 : 0.75)));
  const [left, right] = pull(queue, 10);
  assert.deepEqual([left[9], right[9]], [0.75, 0.25]);
  const mono = new Float32Array(10);
  queue.fill([mono]);
  assert.equal(mono[9], 0.5);
});

test("sigue a una tarjeta que no va exacta, sin cortes ni retraso", () => {
  for (const drift of [0.997, 1, 1.003]) {
    const queue = new SoundQueue(RATE);
    let produced = 0;
    let consumed = 0;
    for (let frame = 0; frame < 60 * 60; frame++) {
      produced += RATE / 59.7275 / queue.speed;
      const count = Math.floor(produced);
      produced -= count;
      queue.push(tone(count));
      consumed += (RATE / 59.7275) * drift;
      while (consumed >= BLOCK) {
        consumed -= BLOCK;
        const [left] = pull(queue, BLOCK);
        if (frame > 60) assert.ok(left.every((sample) => sample === 0.5), `corte con ${drift}`);
      }
    }
    assert.ok(queue.length / RATE < 0.12, `${queue.length / RATE} s de retraso`);
  }
});

test("si nadie escucha, no crece sin fin", () => {
  const queue = new SoundQueue(RATE);
  for (let i = 0; i < 1000; i++) queue.push(tone(800));
  assert.ok(queue.length < RATE);
});
