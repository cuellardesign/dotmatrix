// Corre en el hilo de sonido del navegador, aparte de la página.
import { SoundQueue } from "./queue.ts";

declare const sampleRate: number;
declare class AudioWorkletProcessor {
  readonly port: MessagePort;
}
declare function registerProcessor(name: string, processor: new () => AudioWorkletProcessor): void;

export type ToWorklet = { samples: Float32Array } | { muted: boolean };

registerProcessor(
  "dotmatrix",
  class extends AudioWorkletProcessor {
    readonly #queue = new SoundQueue(sampleRate);

    constructor() {
      super();
      this.port.onmessage = ({ data }: MessageEvent<ToWorklet>) => {
        if ("muted" in data) {
          this.#queue.muted = data.muted;
        } else {
          this.#queue.push(data.samples);
          this.port.postMessage(this.#queue.speed);
        }
      };
    }

    process(_inputs: Float32Array[][], [output]: Float32Array[][]): boolean {
      this.#queue.fill(output);
      return true;
    }
  },
);
