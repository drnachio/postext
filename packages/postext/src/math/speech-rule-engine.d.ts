// The Speech Rule Engine ships no types: the slice ./speech.ts uses.
declare module 'speech-rule-engine' {
  export function setupEngine(options: Record<string, unknown>): Promise<void>;
  export function engineReady(): Promise<void>;
  export function toSpeech(mathml: string): string;
}
declare module 'speech-rule-engine/mjs/common/system.js' {
  export function setupEngine(options: Record<string, unknown>): Promise<void>;
  export function engineReady(): Promise<void>;
  export function toSpeech(mathml: string): string;
}
// wicked-good-xpath ships no types either: a worker lends it to the engine
// whole (./speechWorkerEnv.ts).
declare module 'wicked-good-xpath' {
  const wgx: { install(window?: unknown): void };
  export default wgx;
}
