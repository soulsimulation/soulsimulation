// TRIAL, never merged. node links.mjs <out>: opens public pages signed out and lists the code files each asks for. It only looks.
import { createRequire } from 'node:module'; import { writeFileSync, mkdirSync } from 'node:fs';
const { chromium } = createRequire(process.cwd() + '/apps/web/package.json')('@playwright/test');
const out = process.argv[2]; mkdirSync(out, { recursive: true });
const O = 'https://soul.game', t = (d) => '#t=' + Date.parse(d) * 1000;
const list = [['home', '/'], ['docs', '/docs'], ['docs-build', '/docs/build-a-world'], ['changelog', '/changelog'],
  ['eden-now', '/w/eden/'], ['eden-24nov', '/w/eden/' + t('2026-11-24T22:00Z')], ['eden-25nov', '/w/eden/' + t('2026-11-25T18:00Z')], ['eden-5dec', '/w/eden/' + t('2026-12-05T18:00Z')], ['eden-15dec', '/w/eden/' + t('2026-12-15T18:00Z')],
  ['eden-place', '/w/eden/?place=commons' + t('2026-12-01T18:00Z')], ['eden-at', '/w/eden/?at=10,0' + t('2026-12-10T18:00Z')], ['eden-old-prefix', '/worlds/w/eden/'], ['eden-no-slash', '/w/eden'],
  ['mars27-now', '/w/mars-college-2027/'], ['mars27-25nov', '/w/mars-college-2027/' + t('2026-11-25T18:00Z')], ['mars27-10dec', '/w/mars-college-2027/' + t('2026-12-10T18:00Z')], ['mars27-eye', '/w/mars-college-2027/?eye=-1570,3,980&at=-1570,1.6,1100' + t('2026-12-26T12:10Z')],
  ['bombay', '/w/bombay-beach/'], ['mars-old', '/w/mars/'], ['lm-old', '/w/littlemartians/']];
const rows = [];
for (const [name, path] of list) { const b = await chromium.launch({ channel: 'chromium', args: ['--ignore-gpu-blocklist', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : [])] });
  try { const p = await b.newPage({ viewport: { width: 1280, height: 720 } }), asked = [], errors = [];
    p.on('request', (r) => asked.push(r.url())); p.on('pageerror', (e) => errors.push(String(e).slice(0, 200)));
    let status = null; try { status = (await p.goto(O + path, { waitUntil: 'domcontentloaded', timeout: 60000 }))?.status() ?? null; } catch (e) { errors.push('goto ' + String(e).slice(0, 160)); }
    await p.waitForTimeout(path.startsWith('/w') ? 45000 : 8000);
    const cfg = await p.evaluate(() => { const c = window.__simConfig; return c ? { worldId: c.worldId, worldEngine: c.worldEngine, worldKey: c.worldKey } : null; }).catch(() => null);
    const pill = await p.evaluate(() => [...document.querySelectorAll('button')].map((x) => x.textContent?.trim()).filter((x) => /Live|Earlier/.test(x ?? '')).slice(0, 3)).catch(() => null);
    const files = [...new Set(asked.map((u) => u.split('?')[0]).filter((u) => /\/assets\/.*\.(js|css|wasm)$/.test(u) || /draco/.test(u)).map((u) => u.replace(/^https:\/\//, '')))];
    await p.screenshot({ path: `${out}/${name}.jpg`, type: 'jpeg', quality: 60 }).catch(() => {});
    const row = { name, path, status, end: p.url(), cfg, pill, files, old: files.filter((f) => /old-eden|old-scene-kit|WorldEdenPlace/.test(f)), draco: files.filter((f) => /draco/.test(f)), errors }; rows.push(row);
    console.log(name, status, JSON.stringify(cfg), JSON.stringify(pill), 'code files', files.length, 'OLD', JSON.stringify(row.old), 'draco', JSON.stringify(row.draco), errors.length ? 'errors ' + JSON.stringify(errors.slice(0, 2)) : '');
  } finally { await b.close(); } }
writeFileSync(`${out}/links.json`, JSON.stringify(rows, null, 1)); console.log('LINKS DONE', rows.length);
