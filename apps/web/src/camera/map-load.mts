import { readFileSync } from 'node:fs'; import { gunzipSync } from 'node:zlib';
export const WORLDS = ['littlemartians-two', 'mars-bombay-beach', 'mars-two', 'eden-2026'];
export function said(name: string, dir = process.env.LOOKS_OUT!): any[] {
  const back = (_: string, v: any) => (v && typeof v === 'object' && typeof v.$ === 'string' ? new Uint8Array(Buffer.from(v.$, 'base64')) : v);
  return JSON.parse(gunzipSync(readFileSync(`${dir}/${name}.said.json.gz`)).toString(), back).map((m: any) => (m.c ? (m.t === 'snapshot' ? { t: 'snapshot', s: m.c } : { t: 'part', p: m.c }) : m));
}
