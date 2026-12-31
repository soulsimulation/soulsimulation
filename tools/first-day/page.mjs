// The person's browser: a real Chromium (headed, or headless with the GPU) recording uncut real-speed video, and what
// the page itself draws from, read for the explicit checks.
import { mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { resolvePlaywright, browsersPath, launchArgs } from '../playtest/lib/platform.mjs';
import { launchOptions } from '../world-launcher/deploy/ship/browser.mjs';

export const VIEWPORT = { width: 1280, height: 800 };

/** A browser and a context. On a release runner (SHIP_GPU=<label>, release.yml's and first-day.yml's hardware GL pick)
 *  its flags are the release checks' own (tools/world-launcher/deploy/ship/browser.mjs), never SwiftShader. `ownSignals`:
 *  the caller answers SIGINT and SIGTERM and needs the browser while it does (#8225); Playwright's own answer
 *  closes the browser at once. */
export async function openBrowser({ out, headed = false, gpu = 'metal', env = process.env, ownSignals = false }) {
  browsersPath();
  const pw = resolvePlaywright();
  if (!pw) throw new Error('no Playwright (install the workspace\'s dependencies: pnpm install --frozen-lockfile)');
  const { args } = env.SHIP_GPU ? launchOptions([], env) : launchArgs({ gpu });
  const video = join(out, 'video'); mkdirSync(video, { recursive: true });
  const opts = { viewport: VIEWPORT, recordVideo: { dir: video, size: VIEWPORT }, locale: 'en-US' };
  const browser = await pw.chromium.launch({ headless: !headed, args, ...(ownSignals ? { handleSIGINT: false, handleSIGTERM: false } : {}) });
  const context = await browser.newContext(opts);
  return { context, browser, close: async () => { await context.close(); await browser.close(); } };
}

/** Console errors and page errors, per page, as they come. */
export function watchConsole(page) {
  const errors = [];
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().slice(0, 300)); });
  page.on('pageerror', (e) => errors.push(`pageerror: ${String(e.message ?? e).slice(0, 300)}`));
  // which address failed, its path only (a console 404 does not say); a long one keeps its end, which names the part
  const cut = (path) => (path.length > 160 ? `${path.slice(0, 100)}…${path.slice(-59)}` : path);
  page.on('response', (r) => { if (r.status() >= 400) { try { errors.push(`${r.status()} ${cut(new URL(r.url()).pathname)}`); } catch { /* not a URL */ } } });
  return { errors, since: (n) => errors.slice(n) };
}

/** What the page draws from: its Souls (id, name, doing, position, heading, activity, held thing, seat), what was said,
 *  the camera, the navbar's Souls, the open card, the Live pill and the visible text. */
export function pageState(page) {
  return page.evaluate(() => {
    const v = window.__soulsV2, e = window.__soulsEntity ?? window.__simEntity;
    let frame = null; try { frame = e?.transportFrame?.() ?? null; } catch { /* not yet */ }
    const ents = frame?.entities ?? {};
    const souls = v?.souls ? [...v.souls.values()].map((s) => {
      const en = ents[s.entityId] ?? {};
      return { id: s.id, entityId: s.entityId, name: s.name, doing: s.doing, state: s.state, p: en.p ?? null, yaw: en.yaw ?? null, activity: en.activity ?? null,
        prop: en.state?.prop ?? null, seatHeight: en.state?.seatHeight ?? null };
    }) : [];
    const speech = (v?.speech ?? []).slice(-12).map((x) => ({ soul: x.from?.soulId ?? null, who: x.from?.name ?? null, text: x.text ?? null, tick: x.tick }));
    // #11402: what of it can be read on the screen, and where (a bubble over the head, the open card, a subtitle), and over whose head a
    // mark says that they speak (the bubble itself, else the dot)
    const readable = (el, ...within) => {   // at least half a line of it, inside the screen and every box it scrolls in
      const r = el.getBoundingClientRect(), boxes = [{ top: 0, left: 0, bottom: innerHeight, right: innerWidth }, ...within.map((w) => w.getBoundingClientRect())];
      const high = Math.min(r.bottom, ...boxes.map((b) => b.bottom)) - Math.max(r.top, ...boxes.map((b) => b.top)), wide = Math.min(r.right, ...boxes.map((b) => b.right)) - Math.max(r.left, ...boxes.map((b) => b.left));
      return r.height > 0 && wide > 0 && high > Math.min(r.height, 16) / 2 && el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
    };
    const over = (what) => [...document.querySelectorAll(`.world-speech-bubble > ${what}`)].filter((el) => readable(el)).map((el) => ({ soul: el.parentElement.dataset.soulId, text: el.textContent }));
    const own = (el) => [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join('').trim(), bubbles = over('[data-speech-popup]');
    const shown = {
      words: [...bubbles.map((x) => ({ where: 'above', ...x })),
        ...[...document.querySelectorAll('.human-panel .dlg-lines > li')].filter((li) => readable(li, li.parentElement, li.closest('.human-panel'))).map((li) => ({ where: 'card',
          of: li.closest('.human-panel').querySelector('#soul-card-name')?.textContent?.trim() ?? null, who: li.querySelector('b')?.textContent ?? null, text: own(li) })),
        ...[...document.querySelectorAll('.subtitles p > span')].filter((el) => readable(el)).map((el) => ({ where: 'subtitle',
          who: el.querySelector('b') ? own(el.querySelector('b')).replace(/:$/, '') : null, text: own(el) }))],
      marks: [...new Set([...bubbles, ...over('[data-speaking-dot]')].map((x) => x.soul))],
    };
    const cam = globalThis.__soulsCamera;
    const chip = document.querySelector('.viewer-camera-chip');
    const card = document.querySelector('article.soul-card');
    const q = (s) => document.querySelector(s);
    return {
      at: Date.now(), url: location.href, title: document.title,
      souls, speech, shown,
      camera: cam ? { p: cam.p, pivot: cam.pivot } : null,
      chip: chip ? { camera: chip.dataset.camera ?? null, followSoul: chip.dataset.followSoul ?? null, text: chip.textContent?.trim() ?? '' } : null,
      navbar: [...document.querySelectorAll('.my-souls [aria-label^="Open "]')].map((b) => b.getAttribute('aria-label')),
      card: card ? { name: q('#soul-card-name')?.textContent?.trim() ?? null, status: q('.soul-meta .soul-status')?.textContent?.trim() ?? null,
        statusKey: q('.soul-meta .soul-status')?.dataset?.status ?? null, link: q('button.soul-link')?.dataset?.status ?? null, place: q('.soul-place')?.textContent?.trim() ?? null,
        owner: ['checking', 'connected', 'disconnected', 'approved-waiting', 'pairing'].includes(q('.soul-meta .soul-status')?.dataset?.status ?? '') } : null,
      live: q('[data-viewer-status]')?.textContent?.trim() ?? null,
      // how far the picture is behind the world: the newest tick the stream has, less the tick drawn
      ticks: { server: v?.takes?.serverTick ?? null, drawn: e?.depictedTick ?? null, dt: frame?.dt ?? null },
      signedIn: !!q('summary.account-avatar'),
      text: (document.body?.innerText ?? '').slice(0, 5000),
    };
  }).catch((err) => ({ at: Date.now(), error: String(err.message ?? err).slice(0, 200), souls: [], speech: [], navbar: [], text: '' }));
}

/** Waits for the time pill to say Live. → seconds taken, or null when it never did within `sec`. */
export async function waitLive(page, sec = 15) {
  const t0 = Date.now();
  try { await page.waitForFunction(() => /^Live/.test(document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? ''), null, { timeout: sec * 1000 }); return (Date.now() - t0) / 1000; } catch { return null; }
}

/** A page of the walk's own that is not the one being timed stops drawing: a walk that timed Eden while it drew Eden in a
 *  second page read 23 s where the same machine alone takes about 10. Cookies stay, so a signed-in page is still signed in. */
export const restPage = (page) => page.goto('about:blank').catch(() => {});

/** The page's own marks on its way to Live (sim:<name>, apps/web/src/start/arrival-marks.ts), each at its first time in seconds
 *  since the page began, and how long its main thread was held till then. '' when the page has none. */
export async function wayToLive(page) {
  return page.evaluate(async () => {
    const at = new Map(); for (const m of performance.getEntriesByType('mark')) if (m.name.startsWith('sim:') && !at.has(m.name)) at.set(m.name, m.startTime);
    const end = at.get('sim:live') ?? performance.now(); let held = 0;
    await new Promise((done) => { try { new PerformanceObserver((l, o) => { for (const e of l.getEntries()) if (e.startTime < end) held += e.duration; o.disconnect(); done(); }).observe({ type: 'longtask', buffered: true }); } catch { done(); } setTimeout(done, 500); });
    const way = [...at].filter(([, t]) => t <= end).sort((x, y) => x[1] - y[1]).map(([n, t]) => `${n.slice(4)} ${(t / 1000).toFixed(1)}`);
    return way.length ? `The page's own marks, s: ${way.join(', ')}; main thread held ${(held / 1000).toFixed(1)} s` : '';
  }).catch(() => '');
}

/** Opens the Soul `id`'s card and keeps the person's camera on it, as the card's Follow does. → false when the card
 *  offers no Follow. */
export async function followSoul(page, id) {
  await page.evaluate((id) => { location.hash = `soul/${encodeURIComponent(id)}`; }, id).catch(() => {});
  await pause(1500);
  const follow = page.locator('button.soul-follow').first();
  if (!await follow.isVisible().catch(() => false)) return false;
  if ((await follow.getAttribute('aria-pressed')) !== 'true') await follow.click().catch(() => {});
  return true;
}

export async function shot(page, file) {
  await page.screenshot({ path: file }).catch(() => {});
  return file;
}

/** What on a page shows the signed-in account: the account menu (its avatar, its label, its menu). */
export const ACCOUNT_SELECTOR = '.account-menu, .account-avatar';

/** Run in the page: the signed-in account's label (the avatar's title), or null signed out; and whether that label is
 *  also shown outside the account menu. */
export function accountShown(doc = document) {
  const avatar = doc.querySelector('summary.account-avatar');
  if (!avatar) return { label: null, elsewhere: false };
  const label = (avatar.getAttribute('title') ?? '').trim();
  if (!label || label === 'Your account') return { label: null, elsewhere: false };
  const count = (t) => String(t ?? '').split(label).length - 1;
  const inMenu = [...doc.querySelectorAll('.account-menu')].reduce((n, m) => n + count(m.textContent), 0);
  return { label, elsewhere: count(doc.body?.textContent) > inMenu };
}

/** #8027: a still that may be published (the run's artifact). A signed-out page is shot as it is; a signed-in one with
 *  the account menu masked, and not at all when the account's label shows anywhere else on the page. The judge reads
 *  the full stills (`shot`); only these leave the job. → the file, or null when none was written. */
export async function publicShot(page, file) {
  const a = await page.evaluate(accountShown).catch(() => null);
  if (!a || a.elsewhere) return null;
  mkdirSync(dirname(file), { recursive: true });
  return page.screenshot({ path: file, mask: [page.locator(ACCOUNT_SELECTOR)], maskColor: '#7a7a7a' }).then(() => file, () => null);
}

const pause = (ms) => new Promise((r) => setTimeout(r, ms));

/** Opens `url` in `page` (a new, blank tab) and times the first frame that differs from the one before (#6411
 *  `tLanding`). → {sec (null when nothing changed in `sec`), response} */
export async function openTimed(page, url, { sec = 15, everyMs = 100 } = {}) {
  let prev = await page.screenshot().catch(() => null);
  const t0 = Date.now();
  const nav = page.goto(url, { waitUntil: 'load', timeout: 30_000 }).catch((e) => ({ status: () => `error ${e.message.slice(0, 80)}` }));
  let at = null;
  while (Date.now() - t0 < sec * 1000) {
    const b = await page.screenshot({ timeout: 3000 }).catch(() => null);
    if (b && prev && !b.equals(prev)) { at = Math.round((Date.now() - t0) / 100) / 10; break; }
    if (b) prev = b;
    await pause(everyMs);
  }
  return { sec: at, response: await nav };
}

/** #11909: a request that did not come of this page's New Soul is a line on it, not a card. Says "It is mine" to the one
 *  with `code`, or with the asked-for `name` (or to the first), so that its card comes up. → whether there was one to say it to. */
export async function openLine(page, code = null, name = null) {
  const lines = code ? page.locator(`[data-pair-mine="${code}"]`) : name ? page.locator('[data-pair-line]', { hasText: name }).locator('[data-pair-mine]') : page.locator('[data-pair-mine]');
  if (!await lines.count().catch(() => 0)) return false;
  return lines.first().click({ timeout: 5000 }).then(() => true, () => false);
}

/** The pending approval card on the page, the new engine's (`data-pair-request`, `scope` soul or creator) or the account
 *  card (`data-approval`). → {code, scope, name, text} or null */
export async function readCard(page, scope = 'soul') {
  if (scope === 'soul') await openLine(page);
  return page.evaluate((scope) => {
    const shown = (el) => el.getClientRects().length > 0;
    for (const c of document.querySelectorAll('[data-pair-request][data-pair-state="pending"]')) {
      if (!shown(c) || (scope && c.dataset.pairScope !== scope)) continue;
      return { code: c.dataset.pairRequest, scope: c.dataset.pairScope, name: c.querySelector('.ap-name')?.textContent?.trim() ?? null, button: `[data-pair-approve="${c.dataset.pairRequest}"]` };
    }
    if (scope === 'soul') {
      for (const c of document.querySelectorAll('[data-approval][data-approval-status="pending"]')) {
        if (!shown(c)) continue;
        return { code: c.dataset.approval, scope: 'soul', name: c.querySelector('[data-approval-name]')?.textContent?.trim() ?? null, button: `[data-approve-agent="${c.dataset.approval}"]` };
      }
    }
    return null;
  }, scope).catch(() => null);
}

/** Clicks the card's Approve. → 'the card on the page' or null */
export async function approveCard(page, card) {
  try { await page.locator(card.button).first().click({ timeout: 5000 }); return 'the card on the page'; } catch { return null; }
}

/** The ids of the things in the page's state (the world's entities): every thing the entity layer draws (its model),
 *  and the moving ones of the shown take. The take alone holds only what moves, so a thing placed by God mode (a
 *  bench) was never in it (#6679: a placed bench was never seen). */
export function thingIds(page) {
  return page.evaluate(() => {
    const e = window.__soulsEntity ?? window.__simEntity;
    const ids = new Set();
    try { for (const id of e?.layer?.model?.entities?.keys?.() ?? []) ids.add(id); } catch { /* no layer model */ }
    try { for (const id of Object.keys(e?.transportFrame?.()?.entities ?? {})) ids.add(id); } catch { /* no take */ }
    return [...ids];
  }).catch(() => []);
}

/** Whether God mode says the creator's agent is connected (its panel no longer shows the gateway). */
export function godConnected(page) {
  return page.evaluate(() => { const p = document.querySelector('[data-god-panel]'); return !!p && !p.hasAttribute('data-gateway'); }).catch(() => false);
}

/** God Mode's panel when it is open (apps/web/src/god-ui/GodModal.tsx's `Frame`), and its button (GodButton.tsx). */
export const GOD_PANEL = 'dialog[data-god-modal][open]';
export const GOD_BUTTON = '[data-god-open], [aria-label^="God mode"]';

/** #8204: opens God Mode unless its panel is open already. A new world's page opens at `#god` with the panel open over
 *  the button, so a click there only times out: the button is clicked only when the panel is closed. → {button (the
 *  page has one), already (the panel was open), clicked, open (the panel is visible at the end), error (the click's)}. */
export async function openGod(page, { timeout = 15_000 } = {}) {
  const panel = page.locator(GOD_PANEL).first(), button = page.locator(GOD_BUTTON).first();
  const r = { button: await button.count().then((n) => n > 0, () => false), already: await panel.isVisible().catch(() => false), clicked: false, open: false, error: null };
  if (!r.already) await button.click({ timeout }).then(() => { r.clicked = true; }, (e) => { r.error = String(e?.message ?? e).split('\n')[0]; });
  r.open = r.already || await panel.waitFor({ state: 'visible', timeout }).then(() => true, () => false);
  return r;
}

/** #8304: closes God Mode as the person does to look at what was built, when its panel is open: since #8254 a build
 *  leaves it open, over the middle of the picture. Escape, pressed again when something over the panel took it (the
 *  approved pairing card does). → whether the picture is clear of the panel */
export async function closeGod(page, { tries = 4, waitMs = 1500 } = {}) {
  const panel = page.locator(GOD_PANEL).first();
  for (let n = 0; n < tries; n++) {
    if (!await panel.isVisible().catch(() => false)) return true;
    await page.keyboard.press('Escape').catch(() => {});
    if (await panel.waitFor({ state: 'hidden', timeout: waitMs }).then(() => true, () => false)) return true;
  }
  return false;
}

/** #8206: the post-check's God Mode step. `want` (the person made the world): God Mode opens (`openGod`), else the step
 *  fails. Not `want` (Eden, whose gods the test person is not one of): nothing is clicked, and the page must offer no
 *  God Mode. → openGod's fields plus `errors` (none when the step passed). */
export async function godCheck(page, { want, timeout = 15_000 } = {}) {
  if (want) {
    const r = await openGod(page, { timeout });
    return { ...r, errors: r.open ? [] : ['no God Mode panel' + (r.error ? ` (god click: ${r.error})` : '')] };
  }
  const button = await page.locator(GOD_BUTTON).first().count().then((n) => n > 0, () => false);
  const open = await page.locator(GOD_PANEL).first().isVisible().catch(() => false);
  return { button, already: open, clicked: false, open, error: null,
    errors: button || open ? [`God Mode offered to a person who is not this world's god (button ${button}, panel ${open})`] : [] };
}

/** #9562: run in the page: puts `window.__firstDaySight(id, eye)` there. How much of the thing `id` a camera at `eye`
 *  ([x, y, z]) sees past everything else that is drawn: nine points in the thing's box (its middle, and its corners
 *  drawn in), each seen when no other mesh, the ground included, lies on the line to it. What a line meets inside the
 *  box is the thing itself (many are drawn as one mesh, so no mesh is the thing's own). The meshes answer by their own
 *  `raycast` (the page gives out no Raycaster), and what the page's own camera looks through (`cameraTransparent`)
 *  hides nothing. → {seen (0 to 1), by (the name of what hides most of the rest, or null)}, or null when the page has
 *  no box for it. */
export function installSight() {
  window.__firstDaySight = (id, eye) => {
    const e = window.__soulsEntity ?? window.__simEntity, layer = e?.layer, m = layer?.model, ent = m?.entities?.get?.(id);
    let scene = layer?.group;
    if (!ent || !scene || !e.camera) return null;
    while (scene.parent) scene = scene.parent;
    const box = m.bake(m.resolvedDef(ent.def), ent.params ?? {}, ent.seed ?? 0, ent.shape)?.box, at = m.worldPose(ent), size = ent.s ?? 1;
    if (!box?.every((v) => v > 0)) return null;
    const V = e.camera.position.constructor, c = Math.cos(at.yaw ?? 0), s = Math.sin(at.yaw ?? 0), half = [box[0] * size / 2, box[1] * size / 2, box[2] * size / 2];
    const world = (x, y, z) => [at.x + x * c + z * s, at.y + half[1] + y, at.z - x * s + z * c];
    const inBox = (p) => { const x = p.x - at.x, z = p.z - at.z; return Math.abs(x * c - z * s) <= half[0] + 0.05 && Math.abs(p.y - at.y - half[1]) <= half[1] + 0.05 && Math.abs(x * s + z * c) <= half[2] + 0.05; };
    const meshes = [];
    const walk = (o) => {
      if (!o.visible) return;
      if (o.isMesh && o.userData?.cameraTransparent !== true) meshes.push(o);
      for (const child of o.children) walk(child);
    };
    walk(scene);
    const points = [world(0, 0, 0)];
    for (let k = 0; k < 8; k++) points.push(world(...half.map((h, i) => (k & (1 << i) ? 0.6 : -0.6) * h)));
    const hid = new Map();
    let seen = 0;
    for (const q of points) {
      const origin = new V(...eye), direction = new V(...q).sub(origin), far = Math.hypot(direction.x, direction.y, direction.z);
      direction.normalize();
      const intersectsSphere = (b) => { const d = b.center.clone().sub(origin), t = Math.max(0, d.x * direction.x + d.y * direction.y + d.z * direction.z); return (d.x - direction.x * t) ** 2 + (d.y - direction.y * t) ** 2 + (d.z - direction.z * t) ** 2 <= b.radius ** 2; };
      const caster = { ray: { origin, direction, intersectsSphere }, near: 0.05, far, params: { Mesh: {} } };
      let first = null;
      for (const o of meshes) {
        const hits = [];
        try { o.raycast(caster, hits); } catch { /* a mesh that cannot answer hides nothing */ }
        for (const h of hits) if (h.distance > caster.near && h.distance < far && (!first || h.distance < first.distance) && !inBox(h.point)) first = { distance: h.distance, o };
      }
      if (!first) { seen++; continue; }
      let name = '';
      for (let o = first.o; o && !name; o = o.parent) name = o.name ?? '';
      hid.set(name || 'something with no name', (hid.get(name || 'something with no name') ?? 0) + 1);
    }
    return { seen: seen / points.length, by: [...hid].sort((a, b) => b[1] - a[1])[0]?.[0] ?? null };
  };
}

/** #9562: the camera already on the thing `id` (cameraOnThings) goes round it to a side it is seen from, as a person
 *  turns the view when a tree stands in front: the side it is on when three quarters of the thing are seen, else the
 *  nearest of eight that has them, else the side that sees most. Same distance, same height. → {turned (degrees, 0:
 *  it stayed), seen, before ({seen, by} from where it was)} or null when the page cannot say. */
export async function clearSide(page, id) {
  await page.evaluate(installSight).catch(() => {});
  const side = await page.evaluate(async (id) => {
    const e = window.__soulsEntity ?? window.__simEntity, camera = e?.camera, target = e?.controls?.target;
    if (!camera || !target) return null;
    const pause = (ms) => new Promise((r) => setTimeout(r, ms));
    // looked at from where the flight here ends, not from its way
    for (let was = camera.position.clone(), rests = 0, end = Date.now() + 5000; rests < 2 && Date.now() < end; was = camera.position.clone()) {
      await pause(150);
      const p = camera.position;
      rests = Math.hypot(p.x - was.x, p.y - was.y, p.z - was.z) < 0.01 ? rests + 1 : 0;
    }
    const dx = camera.position.x - target.x, y = camera.position.y, dz = camera.position.z - target.z;
    const eyeAt = (deg) => { const a = deg * Math.PI / 180; return [target.x + dx * Math.cos(a) + dz * Math.sin(a), y, target.z - dx * Math.sin(a) + dz * Math.cos(a)]; };
    let best = null, before = null;
    for (const turned of [0, 45, -45, 90, -90, 135, -135, 180]) {
      const s = window.__firstDaySight(id, eyeAt(turned));
      if (!s) return null;
      before ??= s;
      if (!best || s.seen > best.seen) best = { turned, seen: s.seen };
      if (s.seen >= 0.75) break;
    }
    // a flight to where the camera already is still writes it until it ends: turned until it stays
    const eye = eyeAt(best.turned), there = () => Math.hypot(camera.position.x - eye[0], camera.position.z - eye[2]) < 0.5;
    for (const end = Date.now() + 4000; best.turned && Date.now() < end;) {
      camera.position.set(...eye); camera.lookAt(target); e.controls.update?.();
      await pause(200);
      if (there()) break;
    }
    return there() ? { ...best, before } : { turned: 0, seen: before.seen, before };
  }, id).catch(() => null);
  // the page's own flight keeps the side it starts from, and makes the camera the person's (#8304)
  if (side?.turned) await cameraOnThings(page, [id]);
  return side;
}

/** #9562: what the page says it draws plain because the world does not carry it (stream-scene.ts `plain`), when that is
 *  the settings of its things: planted areas then get the page's default trees, buildings its default colours. → the
 *  page's words, or null */
export function settingsMissing(page) {
  return page.evaluate(() => (window.__soulsStreamScene?.plain ?? []).find((p) => /import does not carry/.test(p)) ?? null).catch(() => null);
}

/** #8228: the things `ids` as the page has them now: each one's definition in the page's model (`def`, what it is
 *  drawn as: checks.mjs `kindOf` reads its kind from it), its place, whether the page draws it, and where in the picture (`at`: x and y from -1 to 1, 0 the middle;
 *  null behind the camera), and how much of it the camera sees past what stands in front (`sight`, `installSight`'s
 *  answer, #9562). A thing no longer in the model is left out. */
export async function thingsOnPage(page, ids) {
  await page.evaluate(installSight).catch(() => {});
  return page.evaluate((ids) => {
    const e = window.__soulsEntity ?? window.__simEntity, layer = e?.layer, camera = e?.camera, out = [];
    for (const id of ids) {
      const ent = layer?.model?.entities?.get?.(id);
      if (!ent) continue;
      const x = { id, def: ent.def ?? null, p: null, drawn: false, at: null };
      try {
        const w = layer.model.worldPose(ent); x.p = [w.x, w.y, w.z];
        x.drawn = layer.keptView?.(id)?.visible === true;
        const obj = layer.contextObjects?.(id)?.[0], v = camera.position.clone();
        if (obj) obj.getWorldPosition(v); else v.set(w.x, w.y, w.z);
        v.y += 0.5;   // the camera is aimed half a metre above the thing's foot (cameraOnThings)
        v.project(camera);
        if (v.z > -1 && v.z < 1) x.at = [v.x, v.y];
        x.sight = window.__firstDaySight?.(id, [camera.position.x, camera.position.y, camera.position.z]) ?? null;
      } catch { /* no place on the page */ }
      out.push(x);
    }
    return out;
  }, ids).catch(() => []);
}

/** #8054: puts the camera on the things `ids` (W3's placed thing), so the still shows it and not a busy scene: their
 *  middle, from the world's model (the entity layer's `worldPose`, else the shown take), from about 12 m (more for a
 *  spread batch). The page's own camera flies there, as God Mode's fly-to does (look-at-request.ts `sim:fly-to`,
 *  #8151): over Broadcast, a camera written from outside is taken back the next frame, so the still was of Broadcast's
 *  own shot (#8304). With no viewer to take the flight, the camera is set along its current heading. It moves only the
 *  person's camera. → {at: [x, y, z], span, moved, looking (the camera looks at them once it has flown)} or null when
 *  no thing of `ids` has a place on the page. */
export function cameraOnThings(page, ids) {
  return page.evaluate(async (ids) => {
    const e = window.__soulsEntity ?? window.__simEntity;
    const m = e?.layer?.model, frame = (() => { try { return e?.transportFrame?.()?.entities ?? {}; } catch { return {}; } })();
    const points = [];
    for (const id of ids) {
      let p = null;
      try { const ent = m?.entities?.get?.(id); if (ent) { const w = m.worldPose(ent); if (Number.isFinite(w?.x)) p = [w.x, w.y, w.z]; } } catch { /* not in the model */ }
      if (!p && Array.isArray(frame[id]?.p)) p = frame[id].p;
      if (p) points.push(p);
    }
    if (!points.length) return null;
    const lo = [0, 1, 2].map((k) => Math.min(...points.map((p) => p[k]))), hi = [0, 1, 2].map((k) => Math.max(...points.map((p) => p[k])));
    const at = [0, 1, 2].map((k) => (lo[k] + hi[k]) / 2), span = Math.max(hi[0] - lo[0], hi[2] - lo[2]);
    const camera = e?.camera, controls = e?.controls;
    if (!camera || !controls?.target) return { at, span, moved: false };
    const aim = { x: at[0], y: at[1] + 0.5, z: at[2], distance: Math.max(12, span * 1.6 + 8) };
    const detail = { ...aim, taken: false };
    try { window.dispatchEvent(new CustomEvent('sim:fly-to', { detail })); } catch { /* no events on this page */ }
    if (!detail.taken) {
      const dir = camera.position.clone().sub(controls.target);
      if (dir.lengthSq() < 1e-6) dir.set(-0.6, 0.5, 0.7);
      dir.normalize();
      if (dir.y < 0.35) { dir.y = 0.35; dir.normalize(); }
      controls.target.set(aim.x, aim.y, aim.z);
      camera.position.copy(controls.target).addScaledVector(dir, aim.distance);
      camera.lookAt(controls.target); controls.update?.();
    }
    // whether the picture is of them: the point in the middle third of the picture, or (no projection) the pivot on it
    const looking = () => {
      if (typeof camera.getWorldDirection === 'function' && typeof camera.position.project === 'function') {
        const v = camera.position.clone().set(aim.x, aim.y, aim.z).project(camera);
        return v.z > -1 && v.z < 1 && Math.abs(v.x) < 0.34 && Math.abs(v.y) < 0.34;
      }
      return Math.hypot(controls.target.x - aim.x, controls.target.z - aim.z) < 1.5;
    };
    const wait = (ms) => new Promise((r) => setTimeout(r, ms));
    await wait(100);   // a camera set from outside is taken back within a frame
    for (const end = Date.now() + 4000; !looking() && detail.taken && Date.now() < end;) await wait(100);
    return { at, span, moved: true, looking: looking() };
  }, ids).catch(() => null);
}
