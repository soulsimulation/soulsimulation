// What the tests in this folder share: the engine's decoder as the page's bundler names it (`replica`, its WASM build), a
// real world on this machine, and the page's stream reader (src/v2-engine/source/worker.ts) on that world's own files.
// v2/tools/ci.sh (`page-served`) builds the package and `worldd` first and runs them one at a time: they time a served
// world on the wall clock. Under apps/web/src the same reader runs on a stand-in for the decoder.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { createConnection, type Socket } from 'node:net';
import { tmpdir } from 'node:os';
import { join, normalize, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { after } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { decode, encode } from 'cborg';
import type { PartRec, Pointer, SnapshotRec } from '../src/v2-engine/source/source.ts';

export const v2 = fileURLToPath(new URL('../../../v2/', import.meta.url));
export const pkg = resolve(v2, process.env.V2_REPLICA_PKG ?? 'target/wasm-load/pkg');
/** One of the engine's programs, built. */
export const program = (name: string): string => {
  const f = resolve(v2, process.env.CARGO_TARGET_DIR ?? 'target', 'debug', name);
  assert.ok(existsSync(f), `${f}: cargo build -p ${name}`);
  return f;
};

assert.ok(existsSync(join(pkg, 'replica.js')), `${pkg}: the WASM steps of v2/tools/ci.sh`);
const replicaUrl = pathToFileURL(join(pkg, 'replica.js')).href;
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: replicaUrl, shortCircuit: true } : next(s, c)) });
export const replica = await import(replicaUrl);
replica.initSync({ module: readFileSync(join(pkg, 'replica_bg.wasm')) });

export const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** What the reader is answered from: `at` gives the answer for one address, null for a file that is not there. The decoder's
 *  own file is read from its package. */
export function serve(at: (url: URL) => Response | null): void {
  globalThis.fetch = (async (input: string | URL) => {
    const url = new URL(String(input));
    if (url.protocol === 'file:') return new Response(readFileSync(url), { headers: { 'content-type': 'application/wasm' } });
    return at(url) ?? new Response(null, { status: 404 });
  }) as typeof fetch;
}

// The reader polls for as long as its page is open: here until the file's tests have ended.
const polls: ReturnType<typeof setInterval>[] = [], every = globalThis.setInterval;
Object.assign(globalThis, { setInterval: (f: () => void, ms: number) => { const t = every(f, ms); polls.push(t); return t; } });
after(() => polls.forEach(clearInterval));

export type Page = { parts: PartRec[]; snapshots: SnapshotRec[]; errors: string[]; pointer: Pointer | null };
let pages = 0;
/** The page's reader on `stream`, a copy of its own, and all it posted. `heard` is told each part as it comes. */
export async function readStream(stream: string, heard?: (p: PartRec) => void): Promise<Page> {
  const page: Page = { parts: [], snapshots: [], errors: [], pointer: null };
  const scope = {
    onmessage: null as null | ((e: unknown) => void),
    postMessage(m: { t: string; p: never; s: never; message: string }) {
      if (m.t === 'part') { page.parts.push(m.p); heard?.(m.p); }
      else if (m.t === 'snapshot') page.snapshots.push(m.s);
      else if (m.t === 'pointer') page.pointer = m.p;
      else if (m.t === 'error') page.errors.push(m.message);
    },
  };
  (globalThis as { self?: unknown }).self = scope;
  await import(`../src/v2-engine/source/worker.ts?page${++pages}`);
  scope.onmessage!({ data: { stream } });
  return page;
}

/** A world of `bodies` bodies (`worldd gateway-link`) that writes its public stream to a folder; nothing in it moves by itself. */
export async function startWorld(o: { lineage: string; bodies: number; args?: string[] }) {
  const work = mkdtempSync(join(tmpdir(), 'souls-served-')), www = join(work, 'www'), sock = join(work, 'w.sock');
  const world = spawn(program('worldd'), ['gateway-link', '--socket', sock, '--lineage', o.lineage.repeat(16), '--epoch', '1', '--log', join(work, 'log'), '--rooms', '1',
    '--bodies', String(o.bodies), '--no-measures', '--www', www, ...(o.args ?? [])], { stdio: ['ignore', 'pipe', 'inherit'] });
  let conn: Socket | null = null;
  after(() => { conn?.destroy(); world.kill('SIGKILL'); rmSync(work, { recursive: true, force: true }); });
  const bodies: string[] = [];
  const dir = await new Promise<string>((ok, no) => {
    world.once('exit', (c) => no(new Error(`worldd exited ${c}`)));
    createInterface({ input: world.stdout! }).on('line', (l) => { if (l.startsWith('body ')) bodies.push(l.slice(5)); if (l.startsWith('stream ')) ok(l.slice(7)); });
  });
  assert.equal(bodies.length, o.bodies);
  const said = new Map<string, number>();
  return {
    bodies, dir: join(www, dir), stream: `http://local/s/${dir.replace(/\/?$/, '/')}`, stop: () => world.kill('SIGKILL'),
    /** The file at an address of the stream, or null. */
    file(url: URL): Uint8Array<ArrayBuffer> | null {
      const f = normalize(join(www, decodeURIComponent(url.pathname.slice(3))));
      return f.startsWith(www) && existsSync(f) ? readFileSync(f) : null;
    },
    /** One intent of `body`, with words as its parameters: a 4-byte length, then the frame. */
    async tell(body: string, verb: string, words: string[], target = ''): Promise<void> {
      while (!existsSync(sock)) await sleep(20);
      if (!conn) { conn = createConnection(sock); await new Promise((r) => conn!.once('connect', r)); conn.on('data', () => {}); }
      const [scope, counter] = body.split('-') as [string, string], n = (said.get(body) ?? 0) + 1;
      said.set(body, n);
      const intent = decode(replica.wireIntent(Buffer.from(scope, 'hex'), BigInt(counter), verb, BigInt(n), new Uint8Array(), BigInt((Date.now() + 60_000) * 1000), target), { useMaps: true }) as Map<number, unknown>;
      intent.set(4, new Map(words.map((w, i) => [i + 1, new Map([[23, new TextEncoder().encode(w)]])])));
      const out = encode(intent), length = Buffer.alloc(4);
      length.writeUInt32BE(out.length);
      conn.write(Buffer.concat([length, out]));
    },
  };
}
