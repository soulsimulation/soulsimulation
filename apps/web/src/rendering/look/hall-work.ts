// #10597: the plain arithmetic for the light in a hall as one question and one answer, for the page and for a worker alike (hall-away.ts asks,
// hall.worker.ts answers): which cells lie inside the shell and the plan of the hall in it, or the light of the lamps.
import type { Plain, Points } from './ceramic/beside.ts';
import { hallPlan } from './hall-light.ts';
import { VolumeFill, volumeGrid, type ToHalf, type VolumeBox, type VolumeGrid, type VolumeLamp, type VolumeOptions } from './light-volume.ts';
import { ShellMask, type KnownShell, type ShellPart } from './shell-mask.ts';

/** One placed copy of a mesh: its own points and corners, how they lie in memory if plainly, and its matrix (column by column). */
export type HallPart = { points: Required<Omit<Points, 'plain'>>; raw?: Plain; by: readonly number[] };
export type FillOptions = Pick<VolumeOptions, 'cell' | 'reach' | 'soft' | 'limit' | 'houses'>;
export type Filled = { grid: VolumeGrid; cells: Float32Array; half: Uint16Array | null };
export type ShellAsk = { what: 'shell'; box: VolumeBox; cell: number; seal: number; parts: Plain[] };
export type FillAsk = { what: 'fill'; box: VolumeBox; lamps: readonly VolumeLamp[]; options: FillOptions; seal: number; shell: KnownShell | null };

/** A corner of the world for every vertex: the same sum as Vector3.applyMatrix4, to the last bit. */
export const shellPart = ({ count, corners, corner, at }: HallPart['points'], e: readonly number[]): ShellPart => ({ triangles: Math.floor(corners / 3), corner, vertices: count, at: (v, out) => {
  at(v, out); const x = out[0], y = out[1], z = out[2], w = 1 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
  out[0] = (e[0] * x + e[4] * y + e[8] * z + e[12]) * w; out[1] = (e[1] * x + e[5] * y + e[9] * z + e[13]) * w; out[2] = (e[2] * x + e[6] * y + e[10] * z + e[14]) * w;
} });
export const lampsFill = (box: VolumeBox, lamps: readonly VolumeLamp[], options: FillOptions, shell: ShellMask | null, toHalf: ToHalf) => new VolumeFill(box, lamps, { ...options, ...(shell && { mask: (x: number, y: number, z: number) => shell.share(x, y, z) }) }, toHalf);

/** What the worker answers. */
export function answered(ask: ShellAsk | FillAsk, toHalf: ToHalf): KnownShell | Filled {
  const { box, seal } = ask;
  if (ask.what === 'fill') {
    const { shell, options } = ask, fill = lampsFill(box, ask.lamps, options, shell && new ShellMask(box, volumeGrid(box, options.cell), [], seal, shell), toHalf);
    fill.step(); return { grid: fill.grid, cells: fill.cells, half: fill.half };
  }
  const mask = new ShellMask(box, volumeGrid(box, ask.cell), ask.parts.map(({ at, index, by }) => shellPart({ count: at.length / 3, corners: index.length, corner: (i) => index[i], at: (v, out) => { out[0] = at[3 * v]; out[1] = at[3 * v + 1]; out[2] = at[3 * v + 2]; } }, by!)), seal);
  mask.step(); return { cells: mask.cells, closed: mask.closed, plan: mask.closed ? hallPlan(mask) : null };
}
