// A slow line in front of servers of this machine: every connection through it shares one speed, and every byte takes
// the line's delay. Real connections, so the browser's own limit of six to a host and its queue are the real ones.
import net from 'node:net';
/** kbit: speed towards the browser; rtt: ms there and back. `through(port)` opens a door in front of a server. */
export function line({ kbit, rtt }) {
  const conns = new Set(), doors = [], perMs = kbit / 8, L = { bytes: 0 };
  let last = performance.now(), purse = 0, turn = 0;
  const tick = setInterval(() => {
    const now = performance.now(); purse = Math.min(purse + (now - last) * perMs, perMs * 60); last = now;
    for (;;) {
      const due = [...conns].filter((c) => c.queue.length && c.queue[0].at <= now); if (!due.length || purse < 1) break;
      const c = due[turn++ % due.length], head = c.queue[0], n = Math.min(1460, head.b.length, Math.floor(purse));
      const cut = head.b.subarray(0, n); purse -= n; c.size -= n; L.bytes += n; if (!c.browser.destroyed) c.browser.write(cut);
      if (n === head.b.length) c.queue.shift(); else head.b = head.b.subarray(n);
      if (c.size < 48_000 && c.held) { c.held = false; c.server.resume(); }
      if (!c.queue.length && c.ended) { c.browser.end(); conns.delete(c); }
    }
  }, 5);
  L.through = (port) => new Promise((done) => {
    const door = net.createServer((browser) => {
      const c = { browser, server: null, queue: [], size: 0, held: false, ended: false }, early = []; conns.add(c);
      const drop = () => { conns.delete(c); browser.destroy(); c.server?.destroy(); };
      const first = (b) => early.push(b);
      browser.on('error', drop); browser.on('close', drop); browser.on('data', first);
      setTimeout(() => { // the handshake costs one way there and back
        if (browser.destroyed) return; browser.off('data', first);
        const s = (c.server = net.connect(port, '127.0.0.1')); s.on('error', drop); for (const b of early) s.write(b);
        browser.on('data', (b) => setTimeout(() => { if (!s.destroyed) s.write(b); }, rtt / 2));
        s.on('data', (b) => { c.queue.push({ at: performance.now() + rtt / 2, b }); c.size += b.length; if (c.size > 64_000) { c.held = true; s.pause(); } });
        s.on('end', () => { c.ended = true; if (!c.queue.length) { browser.end(); conns.delete(c); } });
      }, rtt);
    }).listen(0, '127.0.0.1', () => { doors.push(door); done(door.address().port); });
  });
  L.close = () => { clearInterval(tick); for (const c of conns) { c.browser.destroy(); c.server?.destroy(); } for (const d of doors) d.close(); };
  return L;
}
