// Preloaded (`--import`) into the export's process by ../import-world.ts: it refuses the network. Node's permission
// model does so itself only in the versions that have `--allow-net`. Node 22, which CI runs, has none: there
// `--permission` covers files, child processes, workers and addons, and a connection goes through. This refuses in
// JavaScript, at the one method each way out ends in: net, tls, http, https, http2, fetch and WebSocket all connect
// through net.Socket. It stops code that reaches for the network, not code written to get round it (that takes a
// sandbox outside the process).
import dgram from 'node:dgram';
import dns from 'node:dns';
import { syncBuiltinESMExports } from 'node:module';
import net from 'node:net';

const denied = (what) => Object.assign(new Error(`the export has no network: ${what}`), { code: 'ERR_ACCESS_DENIED', permission: 'Net' });
const put = (on, name, value) => Object.defineProperty(on, name, { value, writable: false, configurable: false, enumerable: true });
const refuse = (on, name, what) => put(on, name, () => { throw denied(what); });

// As a connection the other end refuses: connecting, then the socket's 'error' event, once its caller listens.
put(net.Socket.prototype, 'connect', function connect() {
  this.connecting = true;
  setImmediate(() => this.destroy(denied('connect')));
  return this;
});
refuse(net.Server.prototype, 'listen', 'listen');
for (const name of ['bind', 'connect', 'send']) refuse(dgram.Socket.prototype, name, `dgram ${name}`);
for (const on of [dns, dns.promises, dns.Resolver.prototype, dns.promises.Resolver.prototype])
  for (const name of Object.getOwnPropertyNames(on)) if (/^(lookup|resolve|reverse)/.test(name) && typeof on[name] === 'function') refuse(on, name, `dns ${name}`);
syncBuiltinESMExports(); // `import { lookup } from 'node:dns'` reads the refusal too
