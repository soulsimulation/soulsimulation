// What a run shoots (#9590): the fixed cameras, the named sets and the command line. Pure, so it can be tested.

/** Fixed cameras, world metres, eye then target: eight on the dome, then two that guard Eden (its town, its library). */
export const VIEWS = {
  wide: { world: 'dome', eye: [-190, 70, 170], at: [0, 18, 0] },
  rib: { world: 'dome', eye: [-60, 30, 95], at: [-30, 28, 55] },
  inside: { world: 'dome', eye: [-40, 4, 20], at: [30, 22, -10] },
  floor: { world: 'dome', eye: [10, 12, 30], at: [-10, 0, 0] },
  ribclose: { world: 'dome', eye: [10, 2.83, 52.64], at: [10, 2.94, 54.84] },
  ribclose2: { world: 'dome', eye: [-86.24, 3.32, 18.12], at: [-87.33, 3.43, 20.02] },
  glassclose: { world: 'dome', eye: [-16.93, 3.03, 33.32], at: [-15.03, 3.14, 34.42] },
  dusk: { world: 'dome', eye: [-150, 28, 120], at: [0, 14, 0] },
  'eden-out': { world: 'eden', eye: [140, 16, 62], at: [95, 3, 5] },
  'eden-room': { world: 'eden', eye: [78, 1.7, -4], at: [70, 1.2, -10] },
};
export const WORLDS = { dome: 'https://soul.game/w/verdelis-eden/', eden: 'https://soul.game/w/eden/' };
export const HOURS = ['12:00', '16:40', '22:30'];
const dome = Object.keys(VIEWS).filter((v) => VIEWS[v].world === 'dome');
/** One word for what a lane needs: views at hours. */
export const SETS = {
  quick: [['wide'], ['12:00']],
  day: [['wide', 'rib', 'inside', 'floor'], ['12:00']],
  close: [['ribclose', 'ribclose2', 'glassclose'], ['12:00']],
  glass: [['wide', 'inside', 'glassclose'], ['12:00', '16:40']],
  dusk: [['dusk', 'wide', 'inside'], ['16:40']],
  night: [['wide', 'inside', 'floor', 'dusk'], ['22:30']],
  dome: [dome, ['12:00']],
  all: [dome, HOURS],
  guard: [['eden-out', 'eden-room'], ['12:00']],
};

const many = (v) => v.split(',').map((s) => s.trim()).filter(Boolean);
const need = (ok, say) => { if (!ok) throw Error(say); };
/** `label={...}` or `{...}` (then it is named A, B, C ...). */
export function parseValues(text, i = 0) {
  const m = /^\s*([^={]+?)\s*=\s*(\{[\s\S]*\})\s*$/.exec(text), json = m ? m[2] : text;
  let patch; try { patch = JSON.parse(json); } catch (e) { throw Error(`--values is not JSON: ${e.message}`); }
  need(patch && typeof patch === 'object' && !Array.isArray(patch), '--values takes a JSON object');
  return { label: m ? m[1] : String.fromCharCode(65 + i), patch };
}
const FLAGS = new Set(['reload', 'before-only', 'help']);
/** The command line as { options }, or an error that names the wrong word. */
export function parseArgs(argv) {
  const o = { sets: [], views: [], hours: [], tier: 'full', weather: 'clear', values: [], size: [1920, 1080], time: 'first', frames: 120, repeats: 3, query: '', out: '.local/look-proof', reload: false, beforeOnly: false, dist: null, distBefore: null, lock: null, eye: null, at: null, fov: 45, world: null };
  for (let i = 0; i < argv.length; i++) {
    const word = argv[i]; need(word.startsWith('--'), `not an option: ${word}`);
    const eq = word.indexOf('='), name = word.slice(2, eq < 0 ? undefined : eq);
    if (FLAGS.has(name)) { o[name === 'before-only' ? 'beforeOnly' : name] = true; continue; }
    const v = eq >= 0 ? word.slice(eq + 1) : argv[++i]; need(v !== undefined, `--${name} needs a value`);
    if (name === 'set') for (const s of many(v)) { need(SETS[s], `no set named ${s}: ${Object.keys(SETS).join(', ')}`); o.sets.push(s); }
    else if (name === 'view') for (const s of many(v)) { need(VIEWS[s], `no view named ${s}: ${Object.keys(VIEWS).join(', ')}`); o.views.push(s); }
    else if (name === 'hour') for (const s of many(v)) { need(/^([01]\d|2[0-3]):[0-5]\d$/.test(s), `--hour is HH:MM, not ${s}`); o.hours.push(s); }
    else if (name === 'tier') { need(v === 'full' || v === 'phone', '--tier is full or phone'); o.tier = v; }
    else if (name === 'weather') { need(/^[a-z]+$/.test(v), '--weather is one word'); o.weather = v; }
    else if (name === 'values') o.values.push(parseValues(v, o.values.length));
    else if (name === 'size') { const m = /^(\d{3,4})x(\d{3,4})$/.exec(v); need(m, '--size is WIDTHxHEIGHT'); o.size = [+m[1], +m[2]]; }
    else if (name === 'time') { need(v === 'none' || v === 'first' || v === 'all' || many(v).every((s) => VIEWS[s]), '--time is none, first, all or views'); o.time = v; }
    else if (name === 'frames' || name === 'repeats') { need(/^[1-9]\d{0,3}$/.test(v), `--${name} is a whole number`); o[name] = +v; }
    else if (name === 'fov') { o.fov = Number(v); need(o.fov >= 5 && o.fov <= 120, '--fov is degrees, 5 to 120'); }
    else if (name === 'eye' || name === 'at') { const p = v.split(',').map(Number); need(p.length === 3 && p.every(Number.isFinite), `--${name} is x,y,z`); o[name] = p; }
    else if (name === 'dist') o.dist = v; else if (name === 'dist-before') o.distBefore = v;
    else if (name === 'keep' || name === 'kept') o[name] = v;
    else if (name === 'lock') o.lock = v; else if (name === 'out') o.out = v; else if (name === 'query') o.query = v.replace(/^[?&]+/, '');
    else if (name === 'world') { need(WORLDS[v] || /^https:\/\/[^/]+\/w\/[a-z][a-z0-9-]*\/?$/.test(v), '--world is dome, eden or the https address of a world'); o.world = v; }
    else throw Error(`no option --${name}`);
  }
  need(!o.eye === !o.at, '--eye and --at go together');
  need(!(o.keep && o.kept), '--keep fills a folder, --kept reads one: not both');
  need(!(o.distBefore && !o.dist), '--dist-before needs --dist');
  need(new Set(o.values.map((x) => x.label)).size === o.values.length, 'two --values have one label');
  return o;
}
/** The pages to open: one per world and hour, each with its views, in a fixed order. */
export function pagesOf(o) {
  const jobs = [];
  for (const s of o.sets) for (const h of o.hours.length ? o.hours : SETS[s][1]) for (const v of SETS[s][0]) jobs.push([v, h]);
  for (const v of o.views) for (const h of o.hours.length ? o.hours : ['12:00']) jobs.push([v, h]);
  if (o.eye) for (const h of o.hours.length ? o.hours : ['12:00']) jobs.push(['own', h]);
  if (!jobs.length) for (const h of o.hours.length ? o.hours : SETS.quick[1]) jobs.push(['wide', h]);
  const pages = new Map();
  for (const [name, hour] of jobs) {
    const view = name === 'own' ? { world: 'dome', eye: o.eye, at: o.at } : VIEWS[name], world = o.world ?? view.world, address = WORLDS[world] ?? world.replace(/\/?$/, '/'), key = `${address} ${hour}`;
    if (!pages.has(key)) pages.set(key, { world, address, hour, views: [] });
    const p = pages.get(key); if (!p.views.some((x) => x.name === name)) p.views.push({ name, eye: view.eye, at: view.at });
  }
  return [...pages.values()];
}
/** The address of a shot page. `look` null leaves the switch out of it. */
export function shotUrl(page, o, look) {
  const q = new URLSearchParams({ shot: '1', hour: page.hour, weather: o.weather, quality: o.tier, dpr: '1', appcdn: '0', eye: page.views[0].eye.join(','), at: page.views[0].at.join(',') });
  if (look) q.set('look', look);
  for (const [k, v] of new URLSearchParams(o.query)) q.set(k, v);
  return `${page.address}?${q.toString().replaceAll('%2C', ',').replaceAll('%3A', ':')}#watch`;
}
export const timed = (o, page, view) => (o.time === 'all' || (o.time === 'first' ? page.views[0].name === view : many(o.time).includes(view)));

const sorted = (a) => a.slice().sort((x, y) => x - y);
export const median = (a) => { const s = sorted(a), n = s.length; return n ? (n % 2 ? s[n >> 1] : (s[n / 2 - 1] + s[n / 2]) / 2) : null; };
export const p95 = (a) => { const s = sorted(a); return s.length ? s[Math.min(s.length - 1, Math.ceil(s.length * 0.95) - 1)] : null; };
/** A frame's usual time: the median of means of six frames. The page redraws its shadows every second frame (every third
 *  on a phone), so single frames come in two sizes and their median falls on either. */
export const usual = (a) => { const m = []; for (let i = 0; i + 6 <= a.length; i += 6) m.push(a.slice(i, i + 6).reduce((x, y) => x + y, 0) / 6); return median(m.length ? m : a); };
const r2 = (v) => (v === null ? null : Math.round(v * 100) / 100);
/** One number per repeat, then the median of the repeats; `delta` is the median of each repeat's after minus before. */
export function summary(before, after) {
  const out = {};
  for (const k of ['interval', 'cpu', 'gpu']) {
    const b = before.map((x) => usual(x[k])), a = after.map((x) => usual(x[k]));
    if (b.some((v) => v === null) || a.some((v) => v === null)) { out[k] = null; continue; }
    out[k] = { before: r2(median(b)), beforeP95: r2(median(before.map((x) => p95(x[k])))), after: a.length ? r2(median(a)) : null, afterP95: a.length ? r2(median(after.map((x) => p95(x[k])))) : null,
      delta: a.length ? r2(median(a.map((v, i) => v - b[Math.min(i, b.length - 1)]))) : null, spread: a.length ? [r2(Math.min(...a.map((v, i) => v - b[i]))), r2(Math.max(...a.map((v, i) => v - b[i])))] : null };
  }
  return out;
}
