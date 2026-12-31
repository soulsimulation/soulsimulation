// What the launcher's tests ask it with, and the worlds they give it.
import { request } from 'node:http';
import { Readable, duplexPair } from 'node:stream';
import { slugFor } from './registry.mjs';

const BARE = new Set([204, 205, 304]);

/** Asks a launcher that listens on no port (opened with `listen: false`), over a pair of streams handed to it as the
 *  keeper hands it a connection (keeper.mjs). Takes what fetch takes, an address under `launcher.url` or a path, and
 *  answers a Response; a redirect is answered as it is, never followed. */
export const asker = (launcher) => (address, { method = 'GET', headers = {}, body, signal } = {}) => new Promise((yes, no) => {
  const url = new URL(address, launcher.url), [mine, its] = duplexPair();
  for (const s of [mine, its]) s.setTimeout = s.setNoDelay = s.setKeepAlive = () => s;
  its.remoteAddress = '127.0.0.1';
  request({ createConnection: () => mine, path: url.pathname + url.search, method, signal, headers: { host: url.host, accept: '*/*', connection: 'close', ...headers } }, (r) => {
    const given = new Headers();
    for (let i = 0; i < r.rawHeaders.length; i += 2) given.append(r.rawHeaders[i], r.rawHeaders[i + 1]);
    const bare = method === 'HEAD' || BARE.has(r.statusCode);
    if (bare) r.resume();
    yes(new Response(bare ? null : Readable.toWeb(r), { status: r.statusCode, headers: given }));
  }).on('error', no).end(body);
  launcher.accept(its);
});

/** A world in the launcher's list, as each one the old engine ran is there: a row, and no program. → its slug */
export function listed(launcher, name, more = {}) {
  const slug = slugFor(name, launcher.registry.slugs());
  launcher.registry.add({ slug, name, template: 'empty', port: null, createdAt: Date.now(), ...more });
  return slug;
}
