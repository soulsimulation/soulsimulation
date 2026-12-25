#!/usr/bin/env node
// TRIAL, never merged (#9142): the local world's front door in plain node, for a machine without caddy. Called as run.sh
// and old-page.mjs call theirs (`run --adapter caddyfile --config <file>`): it reads the addresses and folders out of the
// file they wrote (soul-game.caddy with this run's), and routes as that file says. Loopback only.
import http from 'node:http';
import { createReadStream, existsSync, readFileSync, statSync } from 'node:fs';
import { extname, join, normalize } from 'node:path';

const text = readFileSync(process.argv[process.argv.indexOf('--config') + 1], 'utf8');
const port = Number(/^http:\/\/127\.0\.0\.1:(\d+) \{/m.exec(text)[1]);
const proxies = [...text.matchAll(/^\s*reverse_proxy (?:localhost|127\.0\.0\.1):(\d+)/gm)].map(m => Number(m[1]));
const roots = [...text.matchAll(/^\s*root (?:\* )?(\S+)$/gm)].map(m => m[1]);
if (proxies.length !== 9 || roots.length !== 8) throw Error(`front door: the file has changed (${proxies.length} ways, ${roots.length} folders)`);
const [agents, today, boot, , directory, stream] = proxies, [slugs, , dist, , , web] = roots;
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.wasm': 'application/wasm', '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.glb': 'model/gltf-binary', '.woff2': 'font/woff2' };
const isFile = f => { try { return statSync(f).isFile(); } catch { return false; } };
const AGENTS = /^\/w\/([a-z0-9][a-z0-9-]{0,62})\/v2\/(ws|creator-token|creator-upload|creator-edit|creator-helper|entries|kinds|uploads|uploads\/1220[0-9a-f]{64})$/;
const BOOT = /^\/w\/([a-z0-9][a-z0-9-]{0,62})\/v1\/bootstrap$/, CARD = /^\/assets\/(pairing|modulepreload-polyfill)-[A-Za-z0-9_-]+\.js$/;
const PAIRING = /^\/v1\/(pair\/.*|agent\/(account|feedback|reports)(\/.*)?|account\/(view-token|souls(\/(profile|retire|keep|revoke|portrait))?)|worlds\/(handoff\/(offer|cancel|accept)|archive|welcome|visitors|mine))$/;

/** Where one address goes: {file} or {port, path}. */
function way(url) {
  const path = normalize(decodeURI(url.split('?')[0])), active = slug => isFile(join(slugs, slug));
  let m;
  if ((m = AGENTS.exec(path))) return { port: active(m[1]) ? agents : today, path: url };
  if ((m = BOOT.exec(path))) return { port: active(m[1]) ? boot : today, path: url };
  if (path === '/pair' || path === '/pair/') return { file: join(dist, 'pair.html') };
  if (CARD.test(path) && isFile(join(dist, path))) return { file: join(dist, path) };
  if (path.startsWith('/assets/') && isFile(join(web, path))) return { file: join(web, path) };
  if (PAIRING.test(path)) return { port: directory, path: url };
  if (path.startsWith('/s/')) return { port: stream, path: url.slice(2) };
  return { port: today, path: url };
}
const sent = req => ({ ...req.headers, 'x-forwarded-for': '127.0.0.1', 'x-forwarded-proto': 'http', 'x-forwarded-host': req.headers.host });
const agent = new http.Agent({ keepAlive: true });
const server = http.createServer((req, res) => {
  let to; try { to = way(req.url); } catch { return res.writeHead(400).end(); }
  if (to.file) {
    if (!existsSync(to.file)) return res.writeHead(404).end();
    res.writeHead(200, { 'content-type': TYPES[extname(to.file)] ?? 'application/octet-stream', 'content-length': statSync(to.file).size, 'x-souls-system': 'v2' });
    return req.method === 'HEAD' ? res.end() : createReadStream(to.file).pipe(res);
  }
  const out = http.request({ host: '127.0.0.1', port: to.port, path: to.path, method: req.method, headers: sent(req), agent }, back => {
    res.writeHead(back.statusCode, back.rawHeaders); back.pipe(res); back.on('error', () => res.destroy());
  });
  out.on('error', () => (res.headersSent ? res.destroy() : res.writeHead(502).end()));
  res.on('close', () => { if (!res.writableFinished) out.destroy(); });
  req.pipe(out);
});
server.on('upgrade', (req, socket, head) => {
  let to; try { to = way(req.url); } catch { return socket.destroy(); }
  if (to.file) return socket.destroy();
  const out = http.request({ host: '127.0.0.1', port: to.port, path: to.path, method: req.method, headers: sent(req) });
  const raw = back => `HTTP/1.1 ${back.statusCode} ${back.statusMessage}\r\n${back.rawHeaders.reduce((s, v, i) => s + v + (i % 2 ? '\r\n' : ': '), '')}\r\n`;
  out.on('upgrade', (back, up, first) => {
    socket.write(raw(back)); if (first.length) socket.write(first); if (head.length) up.write(head);
    socket.setNoDelay(true); up.setNoDelay(true); up.pipe(socket); socket.pipe(up);
    for (const [a, b] of [[up, socket], [socket, up]]) { a.on('error', () => b.destroy()); a.on('close', () => b.destroy()); }
  });
  out.on('response', back => { socket.write(raw(back)); back.pipe(socket); });
  out.on('error', () => socket.destroy()); socket.on('error', () => out.destroy()); out.end();
});
server.keepAliveTimeout = 120_000; server.requestTimeout = 0;
server.listen(port, '127.0.0.1', () => console.log(`front door on ${port}`));
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, () => process.exit(0));
