// The walk's own browser on a machine without a graphics card; it may open the page with a query, hold the world's parts back for a while, and says what it was answered for the world's own files.
const { resolve } = require('node:path'), { appendFileSync } = require('node:fs');
const { chromium } = require(resolve(process.env.WALK_CHECKOUT, 'apps/web/node_modules/@playwright/test'));
const args = ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'];
const tell = (x) => appendFileSync(process.env.WALK_SEEN, JSON.stringify(x) + '\n');
exports.chromium = new Proxy(chromium, { get(t, k) {
  if (k !== 'launch') return t[k];
  return async (o = {}) => {
    const b = await t.launch({ ...o, args: [...(o.args ?? []), ...args] }), make = b.newContext.bind(b);
    b.newContext = async (...a) => {
      const c = await make(...a), t0 = Date.now(), late = Number(process.env.WALK_LATE_MS ?? 0);
      c.on('response', (r) => { if (/\/v2\/uploads\/1220|\/baseline$|\/g\/[0-9a-f]+\/\d+$/.test(r.url())) tell({ at: Date.now() - t0, status: r.status(), file: r.url().split('/').slice(-2).join('/').slice(0, 100) }); });
      if (late) await c.route(/\/g\/[0-9a-f]{64}\/\d+$/, async (r) => { const wait = late - (Date.now() - t0); if (wait > 0) { tell({ held: r.request().url().split('/').pop(), ms: wait }); await new Promise((go) => setTimeout(go, wait)); } await r.continue().catch(() => {}); });
      const page = c.newPage.bind(c);
      c.newPage = async () => { const p = await page(), go = p.goto.bind(p); p.goto = (u, ...x) => { const w = new URL(u); if (process.env.WALK_LOOK) w.searchParams.set('look', process.env.WALK_LOOK); return go(w.href, ...x); }; return p; };
      return c;
    };
    return b;
  };
} });
