// What a page draws of a kind's shapes, as one file: `packages/form-rules/shapes.json` (#11032). The Soul client carries
// it, so its check before a creator's kind is defined says what the kit rules say. The lists are read from those rules
// (kit.ts, fields.ts, creation-limits.ts), never written by hand; `shapes-list.test.ts` fails when the file
// and the rules differ.
//
//   node packages/generators/src/shapes-list.ts    writes the file
//
// A creator's kind is drawn by kit contract 1 (creator-kinds.ts names none): a primitive or a field that contract refuses, or
// takes and does not draw, is listed under `not_drawn`.
import { realpathSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { z } from 'zod';
import { CREATION_LIMITS } from './creation-limits.ts';
import { KIT_GEOMETRY_FIELDS, KIT_PRIMITIVES, kitPrimitiveFields, plainKitArgs } from './kit.ts';

export const SHAPES_FILE = fileURLToPath(new URL('../../form-rules/shapes.json', import.meta.url));

/** What contract 1 takes without a word and does not draw: every arc but a ring's and a torus's, and these two fields. The kit
 *  rules do not say it, so the page's own meshes are held to it by apps/web/src/gen-mesh/kit-contract-1.test.ts. */
const DRAWS_ARC: readonly string[] = ['ring', 'torus'], UNDRAWN: readonly string[] = ['pattern', 'faces'];

type Schema = { type?: string; minimum?: number; exclusiveMinimum?: number; minItems?: number; items?: Schema; prefixItems?: Schema[] };
/** The least value a field's schema takes; its points all differ, so that an outline has an area. */
function least(s: Schema, n = 1): unknown {
  if (s.prefixItems) return s.prefixItems.map((p, i) => least(p, n ** (i + 1)));
  if (s.type === 'array') return Array.from({ length: s.minItems ?? 1 }, (_, i) => least(s.items ?? {}, i + 1));
  return Math.max(n, s.minimum ?? 0);
}

/** The lists: `shapes_most`, what each primitive reads of the geometry fields, each field's own rule (JSON Schema; lengths in
 *  metres, angles in radians, glow and scale as fractions, as the kit has them), and what is not drawn. */
export function shapesList() {
  const shape = (plainKitArgs.shape.shapes as unknown as z.ZodArray<z.ZodObject>).element;
  const fields = z.toJSONSchema(shape, { io: 'input' }).properties as Record<string, Schema>;
  const drawn = (sh: Record<string, unknown>) => plainKitArgs.safeParse({ v: 1, shapes: [{ kind: 'box', at: [0, 0, 0], ...sh }] }).success;
  const kinds = KIT_PRIMITIVES.filter((kind) => drawn({ kind }));
  const reads = (kind: string) => kitPrimitiveFields({ kind }).filter((f) => drawn({ kind, [f]: least(fields[f]) }) && (f !== 'arc' || DRAWS_ARC.includes(kind)));
  const not = [...KIT_GEOMETRY_FIELDS.filter((f) => !drawn({ [f]: least(fields[f]) })), ...UNDRAWN];
  return {
    shapes_most: CREATION_LIMITS.kitShapes,
    kinds: Object.fromEntries(kinds.map((kind) => [kind, reads(kind)])),
    fields: Object.fromEntries(Object.entries(fields).filter(([f]) => f !== 'kind' && !not.includes(f))),
    not_drawn: { kinds: KIT_PRIMITIVES.filter((kind) => !kinds.includes(kind)), fields: not },
  };
}

/** The file's text: one line a primitive and a field, so a change shows as the line it is. */
export function shapesText(list = shapesList()): string {
  const rows = (o: object) => `{\n${Object.entries(o).map(([k, v]) => `    ${JSON.stringify(k)}: ${JSON.stringify(v)}`).join(',\n')}\n  }`;
  return `{\n  "written_by": "packages/generators/src/shapes-list.ts",\n  "shapes_most": ${list.shapes_most},\n  "kinds": ${rows(list.kinds)},\n  "fields": ${rows(list.fields)},\n  "not_drawn": ${JSON.stringify(list.not_drawn)}\n}\n`;
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) writeFileSync(SHAPES_FILE, shapesText());
