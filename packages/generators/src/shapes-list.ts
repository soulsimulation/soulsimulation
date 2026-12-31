// What a page draws of a kind's shapes, as one file: `packages/form-rules/shapes.json` (#11032). The Soul client carries
// it, so its check before a creator's kind is defined says what the kit rules say. The lists are read from those rules
// (kit.ts, fields.ts, creation-limits.ts), never written by hand; `shapes-list.test.ts` fails when the file
// and the rules differ.
//
//   node packages/generators/src/shapes-list.ts    writes the file
//
// A creator's kind is drawn by kit contract 2 (apps/web/src/v2-engine/full-kit.ts): a primitive or a field that contract
// refuses is listed under `not_drawn`.
import { realpathSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { z } from 'zod';
import { CREATION_LIMITS } from './creation-limits.ts';
import { FACE_LIMITS } from './faces.ts';
import { KIT_GEOMETRY_FIELDS, KIT_PRIMITIVES, kitPrimitiveFields, plainKitArgs } from './kit.ts';

export const SHAPES_FILE = fileURLToPath(new URL('../../form-rules/shapes.json', import.meta.url));

type Schema = { type?: string; anyOf?: Schema[] };
const SQUARE = [[0, 0], [1, 0], [1, 1], [0, 1]], IN = [[0.2, 0.2], [0.4, 0.2], [0.4, 0.4], [0.2, 0.4]];
/** A value of each geometry field that every primitive which reads it takes. */
const VALUES: Record<string, unknown> = { size: [1, 1, 1], r: 0.5, r2: 0.2, h: 1, round: 0.02, segments: 6, arc: 1, profile: [[0.1, 0], [0.2, 0], [0.2, 0.2]], polygon: SQUARE, top: SQUARE, holes: [IN], path: [[0, 0, 0], [0, 1, 0]] };

/** The lists: `shapes_most`, `faces_most` (faces of all of a kind's shapes together), what each primitive reads of the geometry fields, each field's own rule (JSON Schema; lengths in
 *  metres, angles in radians, glow and scale as fractions, as the kit has them), and what is not drawn. The page's own meshes
 *  are held to them by apps/web/src/gen-mesh/kit-drawn.test.ts. */
export function shapesList() {
  const shape = (plainKitArgs.shape.shapes as unknown as z.ZodArray<z.ZodObject>).element;
  const fields = z.toJSONSchema(shape, { io: 'input' }).properties as Record<string, Schema>;
  fields.faces = fields.faces.anyOf![0]; // its other form is contract 1's: anything, and never read
  const taken = (sh: Record<string, unknown>) => plainKitArgs.safeParse({ v: 2, shapes: [{ at: [0, 0, 0], ...sh }] }).success;
  // a loft is its two outlines; a sweep has its own round section, or a `profile` in its place
  const whole = (kind: string) => (kind === 'loft' ? { kind, polygon: SQUARE, top: SQUARE } : { kind });
  const kinds = KIT_PRIMITIVES.filter((kind) => taken(whole(kind)));
  const reads = (kind: string) => [...new Set([...kitPrimitiveFields({ kind }), ...(kind === 'sweep' ? ['profile'] : [])])].filter((f) => taken({ ...whole(kind), [f]: VALUES[f] }));
  const not: string[] = KIT_GEOMETRY_FIELDS.filter((f) => !kinds.some((kind) => reads(kind).includes(f)));
  return {
    shapes_most: CREATION_LIMITS.kitShapes,
    faces_most: FACE_LIMITS.perKit,
    kinds: Object.fromEntries(kinds.map((kind) => [kind, reads(kind)])),
    fields: Object.fromEntries(Object.entries(fields).filter(([f]) => f !== 'kind' && !not.includes(f))),
    not_drawn: { kinds: KIT_PRIMITIVES.filter((kind) => !kinds.includes(kind)), fields: not },
  };
}

/** The file's text: one line a primitive and a field, so a change shows as the line it is. */
export function shapesText(list = shapesList()): string {
  const rows = (o: object) => `{\n${Object.entries(o).map(([k, v]) => `    ${JSON.stringify(k)}: ${JSON.stringify(v)}`).join(',\n')}\n  }`;
  return `{\n  "written_by": "packages/generators/src/shapes-list.ts",\n  "shapes_most": ${list.shapes_most},\n  "faces_most": ${list.faces_most},\n  "kinds": ${rows(list.kinds)},\n  "fields": ${rows(list.fields)},\n  "not_drawn": ${JSON.stringify(list.not_drawn)}\n}\n`;
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) writeFileSync(SHAPES_FILE, shapesText());
