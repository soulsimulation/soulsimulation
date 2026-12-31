// The launcher's tests without a port: a launcher opened with `listen: false` is asked over a pair of streams, handed to
// it as the keeper hands it a connection (keeper.mjs). `asker(launcher)` takes what fetch takes, with a path for the
// address, and answers a Response; a redirect is answered as it is, never followed.
import { request } from 'node:http';
import { Readable, duplexPair } from 'node:stream';

const BARE = new Set([204, 205, 304]);

export const asker = (launcher) => (path, { method = 'GET', headers = {}, body, signal } = {}) => new Promise((yes, no) => {
  const [mine, its] = duplexPair();
  for (const s of [mine, its]) s.setTimeout = s.setNoDelay = s.setKeepAlive = () => s;
  its.remoteAddress = '127.0.0.1';
  request({ createConnection: () => mine, path, method, signal, headers: { host: new URL(launcher.url).host, accept: '*/*', connection: 'close', ...headers } }, (r) => {
    const given = new Headers();
    for (let i = 0; i < r.rawHeaders.length; i += 2) given.append(r.rawHeaders[i], r.rawHeaders[i + 1]);
    const bare = method === 'HEAD' || BARE.has(r.statusCode);
    if (bare) r.resume();
    yes(new Response(bare ? null : Readable.toWeb(r), { status: r.statusCode, headers: given }));
  }).on('error', no).end(body);
  launcher.accept(its);
});
