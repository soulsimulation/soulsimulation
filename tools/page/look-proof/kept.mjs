// A world kept in a folder (#9590): one run saves what the page loads, later runs are answered from there. So every picture shows the same
// moment of the world, and the live world is visited once. Kept is the first answer to each address, and the time: with every clock of the
// page and its workers standing at that time, the reader plays up to it and stays there, whenever and on whatever machine the page is opened.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const HEADERS = /^(content-type|content-range|cache-control|etag|last-modified|access-control-.*|cross-origin-.*|x-souls-.*)$/;
/** Where the page reads the world's newest state: the moment its first answer came is the moment that is kept. */
export const isPointer = (url) => /\/views\/.+\/pointer$/.test(new URL(url).pathname);
/** A file whose address never changes what it holds: only these may still come from the real server when they are not in the folder. */
export const isAsset = (url) => /\.(glb|gltf|bin|ktx2|png|jpe?g|webp|avif|svg|wasm|mp3|ogg|wav|woff2?|ttf|hdr|exr)$/i.test(new URL(url).pathname);
/** What an answer is kept under. The page's own address counts without its query: the camera and the hour stand there. */
export const keyOf = (url, { document = false, range = '' } = {}) => { const u = new URL(url); u.hash = ''; if (document) u.search = ''; return `${u}${range ? ` ${range}` : ''}`; };
/** The clock standing at `at` (ms), as a script: before the page's own scripts, and at the head of each worker's. */
export const clockAt = (at) => `(()=>{const D=Date;if(D.kept)return;const F=new Proxy(D,{construct:(t,a,n)=>Reflect.construct(t,a.length?a:[${at}],n===F?t:n),apply:()=>new D(${at}).toString(),get:(t,k)=>k==='now'?()=>${at}:k==='kept'?true:Reflect.get(t,k)});globalThis.Date=F})();\n`;

export class Kept {
  constructor(dir, index) { this.dir = dir; this.index = index; this.missing = new Set(); this.from = { folder: 0, site: 0 }; }
  /** A folder to fill, or the one that `Kept.open` finds filled. */
  static make(dir, world) { mkdirSync(join(dir, 'files'), { recursive: true }); return new Kept(dir, { world, at: 0, answers: {} }); }
  static open(dir) { const f = join(dir, 'index.json'); if (!existsSync(f)) throw Error(`no kept world in ${dir}`); const i = JSON.parse(readFileSync(f, 'utf8')); if (!(i.at > 0)) throw Error(`${dir} is not whole: the world's state was never read`); return new Kept(dir, i); }
  put(key, { status, headers, body }) {
    if (this.index.answers[key]) return;
    const file = createHash('sha256').update(body).digest('hex'), to = join(this.dir, 'files', file);
    if (!existsSync(to)) { writeFileSync(`${to}.part`, body); renameSync(`${to}.part`, to); }
    this.index.answers[key] = { status, file, headers: Object.fromEntries(Object.entries(headers).filter(([k]) => HEADERS.test(k))) };
  }
  get(key) { const a = this.index.answers[key]; return a ? { status: a.status, headers: a.headers, body: readFileSync(join(this.dir, 'files', a.file)) } : null; }
  /** Written at the end of the run that fills it. The reader is given a moment that is surely behind what it got: a second before the answer. */
  save() { writeFileSync(join(this.dir, 'index.json'), JSON.stringify(this.index, null, 1) + '\n'); return Object.keys(this.index.answers).length; }
  stands(at) { if (!this.index.at) this.index.at = at - 1000; }
}
const about = (q) => ({ document: q.resourceType() === 'document', range: q.headers().range ?? '' });

/** Fills `kept` with what the pages of this context load, while they load it as usual. */
export async function fillFrom(context, kept) {
  const fetched = async (route) => {
    const q = route.request(), got = await route.fetch({ timeout: 90_000 }), answer = { status: got.status(), headers: got.headers(), body: await got.body() };
    if (isPointer(q.url()) && got.ok()) kept.stands(Date.now()); kept.put(keyOf(q.url(), about(q)), answer); kept.from.site++; return answer;
  };
  await context.route((u) => /^https?:$/.test(u.protocol), async (route) => {
    if (route.request().method() !== 'GET') return route.continue();
    try { const { status, headers, body } = await fetched(route), h = { ...headers }; for (const k of ['content-length', 'content-encoding']) delete h[k]; await route.fulfill({ status, headers: h, body }); } catch { await route.abort().catch(() => {}); }
  });
  return fetched;
}
/** Answers the pages of this context from `kept`: nothing of the world comes from its server, no socket is opened and nothing is sent. */
export async function answerFrom(context, kept) {
  const { at } = kept.index, clock = clockAt(at);
  await context.addInitScript({ content: clock });
  await context.routeWebSocket(() => true, () => { /* stays silent: a visitor who looks needs none */ });
  const answer = async (route) => {
    const q = route.request(), a = kept.get(keyOf(q.url(), about(q))); if (a) kept.from.folder++; else kept.missing.add(q.url()); return a ?? { status: 404, headers: { 'access-control-allow-origin': '*' }, body: Buffer.alloc(0) };
  };
  await context.route((u) => /^https?:$/.test(u.protocol), async (route) => {
    const q = route.request(); if (q.method() !== 'GET') return route.fulfill({ status: 204, headers: { 'access-control-allow-origin': '*' } });
    if (!kept.index.answers[keyOf(q.url(), about(q))] && isAsset(q.url())) { kept.from.site++; return route.continue(); }
    const a = await answer(route), script = /worker[^/]*\.js$/i.test(new URL(q.url()).pathname) && a.status === 200;
    return route.fulfill({ ...a, body: script ? Buffer.concat([Buffer.from(clock), a.body]) : a.body });
  });
  return { answer, clock };
}
