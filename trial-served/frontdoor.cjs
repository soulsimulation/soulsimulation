#!/usr/bin/env node
// Stands in for caddy where none is installed: serves the one Caddyfile that run.sh and old-page.mjs write from
// v2/tools/ops/proxy/soul-game.caddy, for a local test world on loopback only. CADDY=<this file>; started as
// `run --adapter caddyfile --config <file>`. It refuses a file whose shape it doesn't know. (Lane N37, 25 Dec 2026.)
const http = require('node:http'), fs = require('node:fs'), path = require('node:path');
const at = process.argv.indexOf('--config'), text = fs.readFileSync(process.argv[at + 1], 'utf8').replace(/^\s*#.*$/gm, '');
const die = (m) => { console.error(`frontdoor: ${m}`); process.exit(1); };
const site = (/^(http:\/\/[^\s{]+) \{/m.exec(text) ?? die('no http address'))[1], url = new URL(site);
if (!['127.0.0.1', 'localhost'].includes(url.hostname)) die(`only loopback, not ${url.hostname}`);
/** The body of the block that starts with `head` (which ends in "{"). Braces inside a word (`{re.x.1}`, `{0,62}`) come in pairs. */
function block(head, from = text) {
  const i = from.indexOf(head); if (i < 0) die(`no "${head}"`);
  let d = 0; const s = i + head.length - 1;
  for (let k = s; k < from.length; k++) { if (from[k] === '{') d++; else if (from[k] === '}' && --d === 0) return from.slice(s + 1, k); }
  return die(`"${head}" does not end`);
}
const ups = (b) => [...b.matchAll(/reverse_proxy (\S+)/g)].map((m) => m[1]);
const root = (b) => (/root (?:\* )?(\S+)/.exec(b) ?? die('no root'))[1];
const rx = (n) => new RegExp((new RegExp(`@${n} path_regexp ${n} (\\S+)`).exec(text) ?? die(`no ${n}`))[1]);
const slugs = root(block('@active file {')), agents = block('handle @agents {');
const pairDir = root(block('handle @pair {')), cardDir = root(block('handle @card {')), webDir = root(block('handle @v2file {'));
const [relay, today] = ups(agents), [bootUp] = ups(block('handle @bootstrap {')), [dir] = ups(block('handle @pairing {'));
const [stream] = ups(block('handle_path /s/* {')), [mcp] = ups(block('handle @mcp {'));
const agentRx = rx('agents'), bootRx = rx('bootstrap'), mcpRx = rx('mcp'), cardRx = new RegExp((/path_regexp card (\S+)/.exec(text) ?? die('no card'))[1]);
const pairing = (/@pairing path (.+)/.exec(text) ?? die('no pairing'))[1].trim().split(/\s+/), copy = /X-Souls-Copy "([^"]*)"/.exec(text)?.[1];
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.glb': 'model/gltf-binary', '.woff2': 'font/woff2' };
const inside = (base, p) => {
  let q; try { q = path.join(base, path.normalize(decodeURIComponent(p))); } catch { return null; }
  return q.startsWith(path.resolve(base) + path.sep) && fs.existsSync(q) && fs.statSync(q).isFile() ? q : null;
};
const active = (slug) => fs.existsSync(path.join(slugs, slug));
/** -> { up, url, sys } or { file, sys } */
function route(raw) {
  const p = raw.split('?')[0]; let m;
  if ((m = agentRx.exec(p))) return active(m[1]) ? { up: relay, url: raw, sys: 'v2' } : { up: today, url: raw, sys: 'today' };
  if ((m = bootRx.exec(p))) return active(m[1]) ? { up: bootUp, url: raw, sys: 'v2' } : { up: today, url: raw, sys: 'today' };
  if (p === '/pair' || p === '/pair/') return { file: inside(pairDir, '/pair.html'), sys: 'v2', extra: { 'x-robots-tag': 'noindex, nofollow' } };
  if (cardRx.test(p) && inside(cardDir, p)) return { file: inside(cardDir, p), sys: 'v2' };
  if (p.startsWith('/assets/') && inside(webDir, p)) return { file: inside(webDir, p), sys: 'v2' };
  if (pairing.some((x) => (x.endsWith('*') ? p.startsWith(x.slice(0, -1)) : p === x))) return { up: dir, url: raw, sys: 'v2' };
  if (p.startsWith('/s/')) return { up: stream, url: raw.slice(2), sys: 'v2' };
  if (mcpRx.test(p)) return { up: mcp, url: raw, sys: 'v2' };
  return { up: today, url: raw, sys: 'today' };
}
const isApi = (p) => /^\/(__sim|v1|s)\/|^\/w\/[^/]+\/v[12]\//.test(p);
const target = (up) => { const i = up.lastIndexOf(':'), h = up.slice(0, i); return { host: h === 'localhost' ? '127.0.0.1' : h, port: Number(up.slice(i + 1)) }; };
const from4 = (q) => q.socket.remoteAddress.replace('::ffff:', '');
const agent = new http.Agent({ keepAlive: true });
const server = http.createServer((q, a) => {
  const r = route(q.url), own = { 'x-souls-system': r.sys, ...(copy ? { 'x-souls-copy': copy } : {}), ...r.extra };
  const weak = { 'x-frame-options': 'SAMEORIGIN', 'content-security-policy': "frame-ancestors 'self'", ...(isApi(q.url) ? { 'x-robots-tag': 'noindex, nofollow' } : {}) };
  if (!r.up) {
    if (!r.file) { a.writeHead(404, { ...weak, ...own }); return void a.end(); }
    const s = fs.statSync(r.file), tag = `"${s.mtimeMs.toString(36)}${s.size.toString(36)}"`;
    const h = { ...weak, ...own, etag: tag, 'last-modified': s.mtime.toUTCString(), 'accept-ranges': 'bytes', 'content-type': TYPES[path.extname(r.file)] ?? 'application/octet-stream' };
    if (q.headers['if-none-match'] === tag) { a.writeHead(304, h); return void a.end(); }
    const m = /^bytes=(\d+)-(\d*)$/.exec(q.headers.range ?? ''), from = m ? +m[1] : 0, to = m && m[2] ? Math.min(+m[2], s.size - 1) : s.size - 1;
    if (m && from > to) { a.writeHead(416, { ...h, 'content-range': `bytes */${s.size}` }); return void a.end(); }
    a.writeHead(m ? 206 : 200, { ...h, 'content-length': to - from + 1, ...(m ? { 'content-range': `bytes ${from}-${to}/${s.size}` } : {}) });
    if (q.method === 'HEAD' || !s.size) return void a.end();
    return void fs.createReadStream(r.file, { start: from, end: to }).pipe(a);
  }
  const headers = { ...q.headers, 'x-forwarded-for': from4(q), 'x-forwarded-proto': 'http', 'x-forwarded-host': q.headers.host };
  const o = http.request({ ...target(r.up), agent, method: q.method, path: r.url, headers }, (b) => {
    const h = { ...b.headers }; for (const k in weak) h[k] ??= weak[k];
    a.writeHead(b.statusCode, { ...h, ...own }); b.pipe(a); b.on('error', () => a.destroy());
  });
  o.on('error', () => { if (a.headersSent) a.destroy(); else { a.writeHead(502, { ...weak, ...own }); a.end(); } });
  a.on('close', () => { if (!a.writableFinished) o.destroy(); }); q.pipe(o);
});
server.on('upgrade', (q, sock, head) => {
  const r = route(q.url); if (!r.up) return void sock.destroy();
  const o = http.request({ ...target(r.up), method: 'GET', path: r.url, headers: { ...q.headers, 'x-forwarded-for': from4(q) } }), end = () => sock.destroy();
  o.on('error', end); sock.on('error', () => o.destroy());
  o.on('response', (b) => { sock.write(`HTTP/1.1 ${b.statusCode} ${b.statusMessage}\r\nconnection: close\r\n\r\n`); b.pipe(sock); });
  o.on('upgrade', (b, up, first) => {
    sock.write(`HTTP/1.1 101 Switching Protocols\r\n${Object.entries(b.headers).map(([k, v]) => `${k}: ${v}`).join('\r\n')}\r\n\r\n`);
    if (first.length) sock.write(first); if (head.length) up.write(head);
    up.setNoDelay(true); sock.setNoDelay(true); up.on('error', end); up.on('close', end); sock.on('close', () => up.destroy()); up.pipe(sock).pipe(up);
  });
  o.end();
});
server.keepAliveTimeout = 60_000; server.requestTimeout = 0;
if (process.env.FD_DUMP) { console.error({ slugs, relay, today, bootUp, dir, stream, mcp, pairDir, cardDir, webDir, n: pairing.length }); process.exit(0); }
server.listen(Number(url.port), '127.0.0.1', () => console.error(`frontdoor: ${site}`));
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, () => process.exit(0));
