// What all bugbots share, made by code and sent as plain arrays, so that a worker can make it (made.worker.ts).
import { paint, type Picture } from './paint.ts';
import { level, type Level } from './shape.ts';

export type Shape = { position: Float32Array; normal: Float32Array; uv: Float32Array; joint: Uint8Array; weight: Float32Array; index: Uint16Array };
export type Ask = { shape: Level } | { paint: string; size: number; colourOnly: boolean };
export type Made = Shape | Picture;
export function make(ask: Ask): Made {
  if ('paint' in ask) return paint(ask.size, ask.paint, ask.colourOnly);
  const m = level(ask.shape);
  return { position: new Float32Array(m.position), normal: new Float32Array(m.normal), uv: new Float32Array(m.uv), joint: new Uint8Array(m.joint), weight: new Float32Array(m.weight), index: new Uint16Array(m.index) };
}
