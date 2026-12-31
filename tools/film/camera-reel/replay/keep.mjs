// camera-reel/replay/keep.mjs: a span of a world's public recording, copied into a folder laid out as a world's own
// `history/` folder, so the box (box.mjs) reads it again and again without asking the site. Files that are there already
// are not asked for again. It reads only what every viewer's page reads (keys: apps/web/src/v2-engine/history-keys.ts).
//
//   node tools/film/camera-reel/replay/keep.mjs --page https://soul.game/w/<world> --from <ISO time> --minutes 12 --out <folder>/history
//   (instead of --page: --history <the history's address, ending in />)
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { isMain } from '../../../lib/is-main.mjs';
import { decode } from '../../../../apps/web/src/v2-engine/source/profile.ts';
import { DAY_US, dayIndexKey, dayIndexOf, headerKey } from '../../../../apps/web/src/v2-engine/history-keys.ts';

/** The bundles of a day's index that a span [fromUs, toUs) needs: the one its start is in, those that begin inside it and the one after. */
export function needed(rows, fromUs, toUs) {
  const first = Math.max(0, rows.findLastIndex((r) => r[0] <= fromUs)), last = rows.findIndex((r) => r[0] >= toUs);
  return rows.slice(first, last < 0 ? rows.length : last + 1);
}

export async function keep({ history, fromUs, toUs, out }) {
  let asked = 0, bytes = 0;
  const get = async (key, always = false) => {
    const file = join(out, key);
    if (!always && existsSync(file)) return new Uint8Array(readFileSync(file));
    asked++;
    const r = await fetch(new URL(key, history), { credentials: 'omit', signal: AbortSignal.timeout(60_000) });
    if (r.status === 404) return null;
    if (!r.ok) throw new Error(`the world's history said ${r.status} for ${key}`);
    const b = new Uint8Array(await r.arrayBuffer());
    mkdirSync(dirname(file), { recursive: true }); writeFileSync(file, b); bytes += b.length;
    return b;
  };
  if (!await get(headerKey())) throw new Error('no history header there');
  let minutes = 0;
  for (let day = Math.floor(fromUs / DAY_US); day <= Math.floor(toUs / DAY_US); day++) {
    const ix = await get(dayIndexKey(day));
    if (!ix) continue;
    for (const [, key] of needed(dayIndexOf(decode(ix)), fromUs, toUs)) { if (!await get(key)) throw new Error(`no bundle ${key}`); minutes++; }
  }
  return { minutes, asked, bytes };
}

if (isMain(import.meta.url)) {
  const args = process.argv.slice(2), opt = (k) => { const i = args.indexOf(`--${k}`); return i >= 0 ? args[i + 1] : undefined; };
  const out = opt('out'), from = Date.parse(opt('from') ?? ''), minutes = Number(opt('minutes') ?? 12);
  if (!out || !(opt('page') || opt('history')) || !Number.isFinite(from)) { console.error('usage: keep.mjs --page <a world\'s page> | --history <address> --from <ISO time> [--minutes 12] --out <folder>'); process.exit(2); }
  const page = opt('page')?.replace(/\/?$/, '/');
  const history = opt('history') ?? new URL((await (await fetch(new URL('views/world.json', page))).json()).history, page).href;
  const r = await keep({ history, fromUs: from * 1000, toUs: (from + minutes * 60_000) * 1000, out });
  console.log(`kept ${r.minutes} minutes in ${out}: ${r.asked} requests, ${(r.bytes / 1e6).toFixed(1)} MB`);
}
