import net from 'node:net';

/**
 * A network drop between a client and its world (#7217): a plain TCP gate, so HTTP and WebSocket alike pass through it.
 * `drop(true)`: every open connection goes silent both ways (nothing is closed, as when a laptop leaves its network)
 * and a new one is held unanswered; `drop(false)`: those connections are cut (reset, as a changed address cuts them)
 * and new ones pass again. `stats()`: connections seen, cut by a drop, open now.
 */
export async function startDropGate({ target, port = 0 }) {
  const up = new URL(target);
  let dropped = false, seen = 0, cut = 0;
  const pairs = new Set(), held = new Set();
  const server = net.createServer((socket) => {
    seen++;
    socket.on('error', () => {});
    if (dropped) { socket.pause(); held.add(socket); socket.on('close', () => held.delete(socket)); return; }
    const upstream = net.connect(Number(up.port || 80), up.hostname);
    const pair = { socket, upstream, dead: false };
    pairs.add(pair);
    socket.on('data', (d) => { if (!pair.dead) upstream.write(d); });
    upstream.on('data', (d) => { if (!pair.dead) socket.write(d); });
    const end = () => { pairs.delete(pair); socket.destroy(); upstream.destroy(); };
    upstream.on('error', end); socket.on('close', end); upstream.on('close', end);
  });
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(port, '127.0.0.1', resolve); });
  return {
    origin: `http://127.0.0.1:${server.address().port}`,
    drop(on) {
      if (on && !dropped) { dropped = true; for (const p of pairs) p.dead = true; }
      else if (!on && dropped) {
        dropped = false;
        for (const p of [...pairs]) if (p.dead) { cut++; p.socket.destroy(); p.upstream.destroy(); }
        for (const s of held) { cut++; s.destroy(); }
        held.clear();
      }
    },
    stats: () => ({ seen, cut, open: pairs.size, held: held.size }),
    async close() {
      for (const p of pairs) { p.socket.destroy(); p.upstream.destroy(); }
      for (const s of held) s.destroy();
      await new Promise((resolve) => server.close(resolve));
    },
  };
}
