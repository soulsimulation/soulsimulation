// What a page draws of a kind's shapes, as one file: `packages/form-rules/shapes.json` (#11032). The Soul client carries
// it, so its check before a creator's kind is defined says what the kit rules say. Everything in it is read from those
// rules (kit.ts, fields.ts, creation-limits.ts), nothing is written by hand; `shapes-list.test.ts` fails when the file
// and the rules differ.
//
//   node packages/generators/src/shapes-list.ts    writes the file
//
// A creator's kind is drawn by kit contract 1 (creator-kinds.ts names none): a primitive or a field that contract refuses
// is listed under `refused`.
import { realpathSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { z } from 'zod';
import { CREATION_LIMITS } from './creation-limits.ts';
import { KIT_GEOMETRY_FIELDS, KIT_PRIMITIVES, kitPrimitiveFields, plainKitArgs } from './kit.ts';

export const SHAPES_FILE = fileURLToPath(new URL('../../form-rules/shapes.json', import.meta.url));

type Schema = { anyOf?: Schema[]; type?: string; minimum?: number; exclusiveMinimum?: number; minItems?: number; items?: Schema; prefixItems?: Schema[] };
/** The least value a field's schema takes; its points all differ, so that an outline has an area. */
function least(s: Schema, n = 1): unknown {
  if (s.prefixItems) return s.prefixItems.map((p, i) => least(p, n ** (i + 1)));
  if (s.type === 'array') return Array.from({ length: s.minItems ?? 1 }, (_, i) => least(s.items ?? {}, i + 1));
  return Math.max(n, s.minimum ?? 0);
}

/** The lists: `shapes_most`, what each primitive reads of the geometry fields, each field's own rule (JSON Schema; lengths in
 *  metres, angles in radians, glow and scale as fractions, as the kit has them), and what is refused. */
export function shapesList() {
  const shape = (plainKitArgs.shape.shapes as unknown as z.ZodArray<z.ZodObject>).element;
  const all = z.toJSONSchema(shape, { io: 'input' }).properties as Record<string, Schema>;
  // `kind` is `kinds` below; one that takes any value (`faces`, which contract 1 never reads) has no rule to tell
  const fields = Object.fromEntries(Object.entries(all).filter(([f]) => f !== 'kind').map(([f, s]) => [f, s.anyOf?.some((o) => !Object.keys(o).length) ? {} : s]));
  const drawn = (sh: Record<string, unknown>) => plainKitArgs.safeParse({ v: 1, shapes: [{ kind: 'box', at: [0, 0, 0], ...sh }] }).success;
  const kinds = KIT_PRIMITIVES.filter((kind) => drawn({ kind }));
  const refused = KIT_GEOMETRY_FIELDS.filter((f) => !drawn({ [f]: least(fields[f]) }));
  return {
    shapes_most: CREATION_LIMITS.kitShapes,
    kinds: Object.fromEntries(kinds.map((kind) => [kind, kitPrimitiveFields({ kind }).filter((f) => drawn({ kind, [f]: least(fields[f]) }))])),
    fields: Object.fromEntries(Object.entries(fields).filter(([f]) => !(refused as readonly string[]).includes(f))),
    refused: { kinds: KIT_PRIMITIVES.filter((kind) => !kinds.includes(kind)), fields: refused },
  };
}

/** The file's text: one line a primitive and a field, so a change shows as the line it is. */
export function shapesText(list = shapesList()): string {
  const rows = (o: object) => `{\n${Object.entries(o).map(([k, v]) => `    ${JSON.stringify(k)}: ${JSON.stringify(v)}`).join(',\n')}\n  }`;
  return `{\n  "written_by": "packages/generators/src/shapes-list.ts",\n  "shapes_most": ${list.shapes_most},\n  "kinds": ${rows(list.kinds)},\n  "fields": ${rows(list.fields)},\n  "refused": ${JSON.stringify(list.refused)}\n}\n`;
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) writeFileSync(SHAPES_FILE, shapesText());
