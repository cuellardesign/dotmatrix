import type { ToWorklet } from "./worklet.ts";
import workletUrl from "./worklet.ts?worker&url";

const DEFAULT_RATE = 48_000;

/** La salida de sonido. Si el navegador no la permite, se juega en silencio. */
export class Speaker {
  /** Velocidad a la que hay que convertir el sonido para no quedarse sin él. */
  speed = 1;
  readonly sampleRate: number;
  readonly #context: AudioContext | undefined;
  readonly #node: AudioWorkletNode | undefined;

  private constructor(context?: AudioContext, node?: AudioWorkletNode) {
    this.#context = context;
    this.#node = node;
    this.sampleRate = context?.sampleRate ?? DEFAULT_RATE;
    node?.port.addEventListener("message", ({ data }: MessageEvent<number>) => (this.speed = data));
    node?.port.start();
  }

  /** Hay que llamarla desde un clic: antes, el navegador no deja sonar. */
  static async open(): Promise<Speaker> {
    try {
      const context = new AudioContext({ latencyHint: "interactive" });
      // Se pide ya, mientras el clic aún cuenta.
      const resumed = context.resume();
      await context.audioWorklet.addModule(workletUrl);
      const node = new AudioWorkletNode(context, "dotmatrix", {
        numberOfInputs: 0,
        outputChannelCount: [2],
      });
      node.connect(context.destination);
      await resumed;
      return new Speaker(context, node);
    } catch (error) {
      console.warn("Sin sonido:", error);
      return new Speaker();
    }
  }

  get works(): boolean {
    return this.#node !== undefined;
  }

  play(samples: Float32Array): void {
    this.#send({ samples }, [samples.buffer]);
  }

  set muted(muted: boolean) {
    this.#send({ muted });
  }

  /** Una llamada o cambiar de aplicación pueden dejarlo parado. */
  wake(): void {
    if (this.#context && this.#context.state !== "running") void this.#context.resume();
  }

  #send(message: ToWorklet, transfer: Transferable[] = []): void {
    this.#node?.port.postMessage(message, transfer);
  }
}
