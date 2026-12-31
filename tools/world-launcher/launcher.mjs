#!/usr/bin/env node
// World launcher (spec <eden4>/29 WP6): one local Node process that keeps a
// registry of worlds and fronts them all on one origin. It runs no world: the
// new engine does (v2/), and the launcher serves their pages and lists.
//
//   node tools/world-launcher/launcher.mjs [--port 4980] [--data <dir>] [--range 5101-5149]
//        [--auth-env <clerk.env> --public-origin https://sim.eden.art]
//        [--templates-dir <dir>]   genesis templates from another folder (default worlds/templates; a staged scene's own)
//        [--new-engine-templates <dir>]  the new engine's published templates (SOULS_V2_TEMPLATES; default the directory's)
//
//   GET  /                       the web app (homepage: worlds + New world)
//   GET  /changelog              the public changelog: CHANGELOG.md rendered into the web build (apps/web/changelog.html)
//   GET  /changelog/<YYYY-MM>    one month's releases, the changelog's archive (#8288)
//   GET  /robots.txt, /sitemap.xml  what crawlers are told (crawl.mjs): public pages and listed worlds only; an unlisted
//                                world's every response is X-Robots-Tag noindex, as is every /__sim JSON answer
//   GET  /__sim/worlds.json      local-worlds/1, extended with slug/name/template/god/entities; with the worlds that have only a new-engine route (D2)
//   GET  /__sim/templates.json   genesis templates (worlds/templates/*.json) + the empty plain; where New world goes to
//                                the new engine, its published templates instead (also worlds.json's `templates`)
//   GET  /__sim/my-souls.json    my-souls/1 (#2466): the signed-in account's own Souls across these worlds (my-souls.mjs), read
//                                from each world's store (a moved world's from the v2 directory; `whole: false` when that could not be read, #9875); 401 signed out. GET /__sim/soul-photo/
//                                <slug>/<soulId>/<sha256>.png: a live Soul's stored photo or portrait by its hash, immutable
//   POST /__sim/worlds           {name, template} → {slug, url}
//                                with a cutover binding (or --create-on-new-engine, SOULS_V2_CREATE=1; off: --no-create-on-new-engine,
//                                SOULS_V2_CREATE=0, then 503 world.old-engine): the directory's create makes it
//                                on the new engine, owned by the signed-in person; served and listed once its route is (0.135 W1)
//   GET  /__sim/worlds/<slug>    one world + what the launcher has seen (looks, agent, previews)
//   GET  /__sim/app-files.json   the web build's own files (assets/: name, bytes, sha256) and their set id, public: what
//                                tools/cdn/mirror-first-load.mjs copies to the asset CDN (#4986, app-files.mjs)
//   GET  /__sim/launcher         its settings and its registry's worlds (diagnostics; direct local requests only)
//   GET  /__sim/whoami           {address}: the address this request is keyed on (first X-Forwarded-For entry, else the peer)
//   GET  /__sim/healthz          {ok, build, worlds, running, caps, memAvailableMb} (also /healthz); clientErrorsNew = error kinds
//                                pages first reported since this build went live (client-errors.mjs)
//   GET  /__sim/glitches         loopback: every world's recoveries and halts by rule and rung; ?world=<slug>[&limit=N] adds its records
//   GET  /__sim/usage            loopback: the daily usage report from <data>/usage.sqlite, ?days=N (usage.mjs; op.mjs usage)
//   GET  /__sim/health           the site owner's health page (health-dash.mjs): a data-free shell; ?json=1 = build, host, every
//                                world, backups, arrivals, new errors, alerts, for loopback or a site owner's Clerk session
//   POST /__sim/client-errors    a page's error beacon (apps/web/src/client-errors.ts); GET: the operator's summary (direct
//                                loopback only; op.mjs client-errors): top errors by count, world, browser, first/last seen, build
//   POST /__sim/op/create-world, /__sim/op/register-fork, /__sim/op/remove-fork  410 world.old-engine: they made old-engine worlds (#6403)
//   POST /__sim/op/set-claimable operator only: {slug, claimable} → a world with no god that nobody may claim (false)
//   POST /__sim/op/set-unlisted  operator only: {slug, unlisted} → left out of worlds.json (the public list), still served
//   POST /__sim/op/set-heap      operator only: {slug, worldHeapMb: MB|null} → recorded; no world runs here to use it
//   POST /__sim/op/set-site      operator only: {uploads?, creation?: boolean} → #2540 site switches, at once (worlds.json
//                                `site`, an audit row): off answers POST to the upload routes 503 site.uploads-paused and
//                                POST /__sim/worlds 503 site.creation-paused, with Retry-After; healthz `site` shows both
//   POST /__sim/op/set-read-workers operator only: {slug, readWorkers: 0-4|null} → recorded, as set-heap
//                                at its URL (listing.mjs; bench worlds, dev and test addresses and "… (scratch)" names are unlisted by default)
//                                (#8240: a world with no old twin: set in its directory row, POST /v1/worlds/operator/settings)
//   POST /__sim/op/archive-world operator only: {slug, reason?} → move <data>/worlds/<slug> to <data>/archive/<id>/world,
//                                unregister it (never deletes; worldops.mjs). restore-world {id} puts it back; list-archive;
//                                audit {slug?} reads <data>/audit.jsonl
//   POST /__sim/worlds/<slug>/unlisted the world's owner (signed in, or their own agent's god token): {unlisted: true|false}
//                                (a world with no old twin: its creator, signed in, set in the directory: routeOnlyUnlisted)
//   POST|DELETE /__sim/worlds/<slug>/thumbnail  the world's owner (signed in, or their own agent's god token) or a signed-in site owner: a 16:9 JPEG as
//                                the body (thumbnail.mjs), or DELETE to fall back to the template's default
//   GET  /__sim/thumbs/<slug>/<sha>.jpg, /__sim/thumbs/_template/<sha>.jpg  the world list's pictures, immutable (#887)
//   POST /__sim/op/soul-pending|soul-approve|soul-message|soul-inbox|soul-delete, /__sim/op/god-pending|god-approve  operator only:
//                                TEST Souls on old worlds flagged test (/__sim/op/set-test, op-souls.mjs): 503, none runs
//   POST /__sim/worlds/<slug>/archive  the world's owner (signed in, or their own agent's god token): {confirm: <slug>, reason?}
//   co-builders and handoff (handoff.mjs), under /__sim/worlds/<slug>/ (co-builders OFF unless --cobuilders or
//   SIM_COBUILDERS=1; one god per world, Gene 2026-10-16): owner: GET cobuilders, POST cobuilders/invite {to?},
//   cobuilders/remove {account}, transfer {to?}, offers/cancel; anyone with the link: GET offer?code=, POST offer/accept
//   {code} (signed in: that is the consent); a co-builder's agent: POST cobuild/pair/start|poll, approved by the co-builder
//   (POST cobuild/pair/approve {code}).
//   /w/<slug>/*                  a world's page, files and reads, answered here: a world with only a new-engine route (no registry
//                                row, no binding; cutover.mjs withRouteOnly, D2) and one its binding routes there (moved, D2b);
//                                its /asset-view/<sha>.glb and /assets/<sha>.<ext> from the release and the upload store (moved-assets.mjs).
//                                Its agents' paths go on to its own gatewayd. A registry world no route names has its page, and
//                                503 world.old-engine for the rest
//
// --base /worlds puts all of the above under one path prefix (/worlds/, /worlds/__sim/…, /worlds/w/<slug>/…,
// /worlds/assets/…), so one reverse-proxy rule serves the launcher beside another release on the same origin
// without touching its /, /assets, /__sim, /v1 or /w/<its worlds>. The web build must be made with
// `vite build --base <base>/` plus apps/web/src/base-path.ts (tools/world-launcher/deploy/release.sh does both).
//
// --old-worlds-root (stage `legacy`): the three original worlds at the site root, moved off
// the laptop. No --base; only the forks eden/mars/littlemartians (op register-fork, removed in #6403), served at /w/<key> where the
// laptop served them, and the root web build's "Sim" world list at /. Nothing new is created here (new worlds live under
// /worlds). Root paths a world page asks for go where the laptop proxy sent them (tools/core/multiworld/proxy.mjs
// worldForPath, deleted, see git history), with the laptop's public settings (INVITE_REQUIRED=0, SEED_NATIVES=0). The old->new redirect switch is <data>/redirects.json (redirects.mjs), read per request, off by default.
//
// Production (lane P3; tools/world-launcher/deploy/): --base /worlds --public-origin https://sim.eden.art
// --auth-env <path> --max-worlds N --max-running N --min-free-mb N --world-heap-mb N --create-limit N (--max-worlds,
// --max-running and --world-heap-mb are only shown, as is --worlds-mem-mb N). A host may still pass flags of the old
// worlds' processes (--eager, --unload-still, …) and keep <data>/launcher-settings.json: they change nothing. Dev auth
// only on an http origin. --disk-min-free-mb N (#2538, off when absent): an overload guard against filling
// the disk, not a limit on anyone; under N MB free on the data disk (read at most every 30 s), POST /__sim/worlds answers
// 503 host.disk-low with Retry-After and healthz raises the host code `disk`.
//
// Sign-in: dev auth (local names) by default. With --auth-env <file> (or SIM_AUTH_ENV_FILE) every world signs in
// with Clerk: dev tokens are refused, all worlds share one account registry (<data>/accounts.sqlite), and
// POST /__sim/worlds needs the creator's Clerk session token. The launcher itself learns only the public Clerk settings.
// --public-origin is the origin people use (it must be one of CLERK_AUTHORIZED_PARTIES).
//
// Every world serves the Soul client v2/client/release.json pins, with its guides (/soul.mjs, /eden.mjs, /skill.md,
// /instructions.md); cutover.mjs answers for them.
//
// Under the keeper (keeper.mjs; deploy/sim-worlds@.service) the launcher is one *generation*: it does not listen; the
// keeper passes it each connection, and on a release (systemctl reload) a newer generation takes its place (handover below), so
// the port never closes. The keeper outlives releases: its messages about worlds to hand over are answered with none.
//
// Local only: binds 127.0.0.1, no credentials, no tunnels.
import { isMain } from '../lib/is-main.mjs';
import { authorizedPartiesOverride, publicAuthEnvironment } from './clerk-public-env.mjs';
import { satelliteSettings, primarySignInPage } from './clerk-satellite.mjs';
import { execFileSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { Agent, createServer, request } from 'node:http';
// Requests to a world (and its read workers) each get a new loopback connection: with a kept-alive one, a world whose loop
// stalls closes the idle socket just as the next request is written on it (ECONNRESET on a reused socket, seen at N = 24
// on the live copy: POST /v1/souls and every POST answered 502 world.unavailable, never retried). Hop-by-hop headers stay on their hop.
const WORLD_AGENT = new Agent({ keepAlive: false });
const hopless = (h) => { const { connection: _c, 'keep-alive': _k, ...rest } = h; return rest; };
import { clientErrors } from './client-errors.mjs';
import { platformFeed, shippedFrom } from './feed.mjs';
import { healthDash } from './health-dash.mjs';
import { readGlitches } from './glitches.mjs';
import { usageRollup } from './usage.mjs';
import { ownerOverview } from './owner-overview.mjs';
import { connect, isIP } from 'node:net';
import { createReadStream, existsSync, readdirSync, readFileSync, statSync, statfsSync } from 'node:fs';
import { monitorEventLoopDelay } from 'node:perf_hooks';
import { brotliCompressSync, gzipSync, constants as zlibConstants } from 'node:zlib';
import { dirname, extname, join, normalize, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { DatabaseSync } from 'node:sqlite';
import { NEW_ENGINE_TITLES, Registry, SLUG_RE, cachedTemplates, isTimeZone, listNewEngineTemplates, readWorkersOf, slugFor, worldHeapMb, worldIdOf } from './registry.mjs';
import { canonicalRequest } from './world-urls.mjs';
import { lookSwitch } from './look-switch.mjs';
import { DIRECTORY_WORLD_ROUTES, cutoverFence, routeOnlyId, searchPlaces, searchText } from './cutover.mjs';
import { appFiles } from './app-files.mjs';
import { movedAssets } from './moved-assets.mjs';
import { placeShotKeeper, placeShots } from './place-shots.mjs';
import { coverKeeper, pastTemplate, worldCovers } from './world-covers.mjs';
import { legacyWorldFor, redirectSwitch } from './redirects.mjs';
import { verifiedCreator } from './creator-auth.mjs';
import { memAvailableMb, productionSettings } from './production.mjs';
import { makeHandoff } from './handoff.mjs';
import { launcherFlood, listenTimeoutMs, refusalBody, requestClass, soulCeilings } from './flood.mjs';
import { readLive, serveMetrics } from './metrics.mjs';   // lane L7
import { readAlertProblems } from './telemetry/alerts.mjs';   // #2541
import { defaultSiteLog, newEngineClock, soulPathId, withInlineConfig, withWorldClock, withWorldMeta } from './page-meta.mjs';
import { soulNames } from './soul-names.mjs';
import { addresses, partsOf, slugOf, thingsJson, thingsLines, worldThings } from './things.mjs';
import { addressKey, forwardedAddress } from './address-key.mjs';
import { archiveWorld, archivedSlugs, audit, listArchive, readAudit, restoreWorld, tokenLabel } from './worldops.mjs';
import { isUnlisted, publicWorlds } from './listing.mjs';
import { NOINDEX, SITE_REDIRECTS, faviconAsset, robotsTxt, securityTxt, sitemapXml } from './crawl.mjs';
import { siteLlmsTxt, worldLlmsTxt } from './mcp-card.mjs';
import { opSoul, opSetTest } from './op-souls.mjs';
import { accountSouls, directorySouls, soulPhoto } from './my-souls.mjs';
import { THUMB, THUMB_CACHE, THUMB_PATH, adminVetoes, clearThumbnail, intakeThumbnail, pruneThumbnails, rateRefusal, templateThumbs, thumbnailFile, thumbnailOf, thumbnailRate, writeThumbnail } from './thumbnail.mjs';
/** #2515 (E3): what the CDN may keep of a public answer that is the same for every caller without a token: 5 s, then served stale for 30 s while it asks again. docs/operations/cdn.md */
const EDGE_BRIEF = { 'cloudflare-cdn-cache-control': 'max-age=5, stale-while-revalidate=30' };
// The host check's last result, if the sim-worlds-health timer runs; stale (>30 min) counts as not ok.
function hostHealth(dataDir) {
  try { const h = JSON.parse(readFileSync(join(dataDir, 'host-health.json'), 'utf8')); const stale = Date.now() - Date.parse(h.at) > 30 * 60e3; return stale ? { ...h, ok: false, stale: true, codes: ['stale'] } : h; } catch { return null; }
}

const here = dirname(fileURLToPath(import.meta.url));
export const ROOT = resolve(here, '../..');
/** Keep-alive idle timeout of the public server: longer than Caddy's upstream idle timeout (2 min). */
export const KEEP_ALIVE_MS = 130_000;
/** #2304 A4: declared crawlers and link-preview fetchers. The old engine's own renderer (EdenEyes/1) is not one. */
const CRAWLER_UA = /Googlebot|Google-InspectionTool|GoogleOther|AdsBot-Google|Mediapartners-Google|Storebot-Google|bingbot|BingPreview|msnbot|DuckDuckBot|DuckAssistBot|Baiduspider|YandexBot|YandexImages|Yeti\/|Sogou|Exabot|SeznamBot|Applebot|PetalBot|facebookexternalhit|facebookcatalog|meta-externalagent|Facebot|Twitterbot|LinkedInBot|Slackbot|Slack-ImgProxy|Discordbot|TelegramBot|WhatsApp|SkypeUriPreview|Pinterestbot|redditbot|Embedly|Iframely|vkShare|Mastodon\/|Bluesky Cardyb|Snap URL Preview|GPTBot|ChatGPT-User|OAI-SearchBot|ClaudeBot|Claude-User|Claude-SearchBot|anthropic-ai|PerplexityBot|Perplexity-User|CCBot|Bytespider|Amazonbot|AhrefsBot|SemrushBot|MJ12bot|DotBot|DataForSeoBot|BLEXBot|ia_archiver|archive\.org_bot|Qwantbot|MojeekBot|Google-Extended|cohere-ai|Diffbot|YouBot/i;
export const crawlerAgent = (ua) => typeof ua === 'string' && !/EdenEyes\/1/.test(ua) && CRAWLER_UA.test(ua);
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.webp': 'image/webp', '.glb': 'model/gltf-binary', '.bin': 'application/octet-stream', '.wasm': 'application/wasm', '.woff2': 'font/woff2', '.ico': 'image/x-icon', '.webmanifest': 'application/manifest+json', '.md': 'text/markdown; charset=utf-8', '.txt': 'text/plain; charset=utf-8' };
/** #896: does this Accept header prefer Markdown? text/markdown with q > 0 and above text/html's q (a tie goes to the one
 *  listed first); media types are case-insensitive. Browsers never name text/markdown, so they get HTML. */
export function wantsMarkdown(accept = '') {
  let md = null, html = null;
  for (const [i, part] of String(accept).toLowerCase().split(',').entries()) {
    const [type, ...params] = part.split(';').map((s) => s.trim());
    const qp = params.find((p) => p.startsWith('q=')), q = qp ? Number(qp.slice(2)) : 1;
    if (!Number.isFinite(q)) continue;
    if (type === 'text/markdown' && md === null) md = { q, i };
    if ((type === 'text/html' || type === 'application/xhtml+xml') && (html === null || q > html.q)) html = { q, i };
  }
  if (!md || md.q <= 0) return false;
  return !html || md.q > html.q || (md.q === html.q && md.i < html.i);
}
/** #896: the web-build file for a docs or changelog path: /docs, /docs/<page>[/] -> its HTML (docs[/<page>]/index.html) or, at
 *  <path>.md or when the Accept header prefers Markdown (wantsMarkdown), its Markdown twin; /changelog.md -> changelog.md;
 *  /changelog/<YYYY-MM>[.md] -> a month's archive page (changelog/<YYYY-MM>.html) or its twin (#8288). */
export function docFile(path, accept = '') {
  const md = wantsMarkdown(accept);
  if (path === '/changelog.md' || (md && (path === '/changelog' || path === '/changelog/'))) return 'changelog.md';
  // #8288: a month's archive page, /changelog/<YYYY-MM>, and its twin
  const month = /^\/changelog\/(\d{4}-\d{2})(\.md)?$/.exec(path);
  if (month) return month[2] || md ? `changelog/${month[1]}.md` : `changelog/${month[1]}.html`;
  const m = /^\/docs((?:\/[a-z0-9-]+)*)(\.md|\/)?$/.exec(path);
  if (!m) return null;
  return m[2] === '.md' || md ? `docs${m[1]}.md` : `docs${m[1]}/index.html`;
}
// #1750 (#981's fold-in): an answer the launcher gives itself (a refusal, a ceiling, an unavailable world) says so in
// Server-Timing (`launcher;desc=answered`), so a client never mistakes it for the world's time
const launcherTiming = (res, desc) => { const t0 = res.req?.simT0; return `launcher;${t0 !== undefined ? `dur=${(performance.now() - t0).toFixed(1)};` : ''}desc=${desc}`; };
const json = (res, status, body, headers = {}) => { res.writeHead(status, { 'content-type': 'application/json', 'cache-control': 'no-store', 'x-robots-tag': NOINDEX, 'server-timing': launcherTiming(res, 'answered'), ...headers }).end(JSON.stringify(body)); };
const BUILD = (() => { try { return readFileSync(join(dirname(fileURLToPath(import.meta.url)), '../../BUILD'), 'utf8').trim(); } catch { return 'dev'; } })();
/** Direct requests from this machine (not through a reverse proxy, which adds x-forwarded-for). */
const sameName = (a, b) => String(a ?? '').trim().toLowerCase() === String(b ?? '').trim().toLowerCase();
const direct = (req) => !req.headers['x-forwarded-for'] && ['127.0.0.1', '::1', '::ffff:127.0.0.1'].includes(req.socket.remoteAddress ?? '');
/** #2540: a world's upload routes (POST): god assets, art media, bodies. The world thumbnail is the launcher's own route. */
const UPLOAD_ROUTE = /^\/v1\/(?:god\/assets|art\/media|edge\/body\/uploads)\/?$/;
/** #2540: the operator's switches (op.mjs set-site): a named, retriable answer, never a failure midway. */
const SITE_PAUSED = {
  uploads: [refusalBody('site.uploads-paused', 'Uploads are paused on this site for now; everything else in the world works as usual. Nothing was stored. Try again in 10 minutes.', 600_000, 'site'), { 'retry-after': '600', 'cache-control': 'no-store' }],
  creation: [refusalBody('site.creation-paused', 'New worlds are paused on this site for now; existing worlds are open as usual. Nothing was made. Try again in 10 minutes.', 600_000, 'site'), { 'retry-after': '600', 'cache-control': 'no-store' }],
};

/**
 * @param {{ port?: number, dataDir?: string, range?: [number, number], root?: string, webDir?: string,
 *           templatesDir?: string, marsWebDir?: string, log?: (s: string) => void,
 *           publicOrigin?: string, devAuth?: boolean, authEnvFile?: string, clerkSatellite?: string, clerkSignInUrl?: string, clerkLegacySatellites?: string, clerkAuthorizedParties?: string, maxWorlds?: number, maxRunning?: number,
 *           minFreeMb?: number, worldHeapMb?: number, createLimit?: number, diskMinFreeMb?: number, diskFreeMb?: () => number, base?: string,
 *           placeShotsDraw?: boolean }} cfg
 * Without the production fields the launcher behaves as it always did locally (dev auth, 200 worlds, origin = bind).
 */
export async function openLauncher(cfg = {}) {
  const root = resolve(cfg.root ?? ROOT);
  const port = cfg.port ?? 4980;
  const range = cfg.range ?? [5101, 5149];
  if (!Number.isInteger(port) || !range.every(Number.isInteger) || range[0] > range[1]) throw new Error('launcher: explicit integer port and child range required');
  if (port >= range[0] && port <= range[1]) throw new Error('launcher: the proxy port must be outside the child range');
  const dataDir = resolve(cfg.dataDir ?? join(root, '.lane/launcher'));
  const webDir = resolve(cfg.webDir ?? join(root, 'apps/web/dist'));
  const templatesDir = resolve(cfg.templatesDir ?? join(root, 'worlds/templates'));
  // 24 Nov: a moved world's models and pictures, from the release's core assets and the box's shared upload store, as
  // its old process served them (moved-assets.mjs)
  const shots = placeShots({ dir: join(dataDir, 'place-shots'), log: (s) => log(s) });   // a moved world's kept Explore pictures (place-shots.mjs)
  const movedAsset = movedAssets({ root: resolve(cfg.coreAssetRoot ?? root), assetDir: resolve(cfg.assetDir ?? process.env.ASSET_DIR ?? join(dataDir, 'worlds', 'assets')) });
  const templateList = cachedTemplates(templatesDir);   // P2: never parse ~2 MB of templates per proxied request
  // 27 Nov: where New world goes to the new engine (v2CreateOn), the dialog offers the directory's published templates
  // (the folder DIRECTORYD_TEMPLATES names; souls-directory.service's by default), never the old engine's genesis files
  const v2TemplatesDir = resolve(cfg.v2TemplatesDir ?? process.env.SOULS_V2_TEMPLATES ?? '/usr/local/lib/souls/templates');
  let v2Templates = { at: -Infinity, list: [] };
  const newEngineTemplates = () => {
    if (Date.now() - v2Templates.at > 2000) v2Templates = { at: Date.now(), list: listNewEngineTemplates(v2TemplatesDir) };
    return v2Templates.list;
  };
  const offeredTemplates = () => (v2CreateOn() ? newEngineTemplates() : templateList().map(({ file: _f, ...t }) => t));
  const defaultThumbs = templateThumbs(cfg.templateThumbsDir ?? join(templatesDir, 'thumbs'));   // #887: pulled from the asset CDN, may be absent
  // #887: the site admin's vetoes apply to thumbnails as to every upload. The site log is the one the worlds share: by
  // default <data>/worlds/assets/moderation-site.jsonl (each world's DATA_DIR/../assets), unless the environment names it.
  const vetoed = adminVetoes({ ttlMs: cfg.moderationVetoTtlMs, siteLog: cfg.moderationSiteLog ?? (process.env.SIM_MODERATION_SITE_LOG || process.env.ASSET_DIR ? defaultSiteLog() : join(dataDir, 'worlds', 'assets', 'moderation-site.jsonl')) });
  const worldModeration = (w) => (w ? { file: join(registry.worldDir(w.slug), 'sim.db'), worldId: worldIdOf(w) } : null);
  // the card's picture shows the world itself (27 Nov): its owner's, else the launcher's own drawing of it
  // (world-covers.mjs), else its fullest kept Explore place picture (a moved world's, place-shots.mjs), and only then its
  // template's default (the empty plain's is bare grass, whatever was built on it since), never for a world with places
  // of its own (#7931: Verdelis Eden's card was bare grass): no picture until it is drawn
  const covers = worldCovers({ dir: join(dataDir, 'covers') });
  const thumbView = (w) => {
    const t = thumbnailOf(w, { base: B, defaults: defaultThumbs, vetoed: (sha, x) => vetoed(sha, worldModeration(x)) });
    if (t.thumbnailSource === 'owner') return t;
    const own = covers.current(w.slug);
    if (own && !vetoed(own.sha, worldModeration(w.routeOnly ? null : w))) return { thumbnail: `${B}/__sim/thumbs/${w.slug}/${own.sha}.jpg`, thumbnailSource: 'drawn' };
    const c = moved(w) ? shots.cover(w.slug) : null;
    return c ? { thumbnail: `${wp(w.slug)}${c}`, thumbnailSource: 'place' } : pastTemplate(t, (w.routeOnly ? null : cutover?.publishedPlaces(w)?.places)?.length ?? 0); };
  /** #8158: a world page's card: its own title and links, its cover as the picture (the owner's, else the launcher's
   *  drawn 1280×720 JPEG; else the build's own card), and on a shared Soul's path (`/soul/<id>`) that Soul's. */
  const pageMeta = (w, slug, rest) => {
    const t = thumbView(w), image = t.thumbnail && (t.thumbnailSource === 'owner' || t.thumbnailSource === 'drawn')
      ? { url: `${publicOrigin}${t.thumbnail}`, ...(t.thumbnailSource === 'drawn' ? { width: 1280, height: 720 } : {}) } : null;
    return { name: w.name ?? slug, url: `${publicOrigin}${wp(slug)}/`, image, soul: soulPathId(rest) };
  };
  /** #8167: a shared Soul's card names it: the name its world publishes to every viewer, read from the world's public
   *  stream where a viewer reads it, at the public origin (`soulNamesOrigin` names another, a test's stand-in), within
   *  a fixed bound (soul-names.mjs), else none ("A Soul in <world>"). Answers `meta` with `soulName` when one was read. */
  const namesReader = soulNames({ log: (s) => log(s), ...cfg.soulNames });
  const withSoulName = async (w, meta) => {
    const stream = cutover?.v2Stream(w);
    const soulName = stream ? await namesReader.nameOf(new URL(stream, cfg.soulNamesOrigin ?? publicOrigin).href, meta.soul, cutover.replicaFiles(w)) : null;
    return soulName ? { ...meta, soulName } : meta;
  };
  /** #10216: what stands in a world, and one of its places as one GLB (things.mjs): read from the world's public stream
   *  where a viewer reads it, its models from its own gateway (the uploads any viewer is served). Answers true when it
   *  took the request; a world without a stream of its own, or an unlisted one, has none (as its llms.txt). */
  const thingsReader = worldThings({ log: (s) => log(s), ...cfg.worldThings });
  /** What the reader needs of a world; null when it has no public stream of its own. */
  function thingsWorld(w) {
    const stream = cutover?.v2Stream(w), replica = stream ? cutover.replicaFiles(w) : null, gateway = stream ? cutover.gatewayAt(w) : null;
    return w && stream && replica && gateway ? { key: w.slug, name: w.name ?? w.slug, url: `${publicOrigin}${wp(w.slug)}/`, stream: new URL(stream, cfg.soulNamesOrigin ?? publicOrigin).href, uploads: `http://${gateway.host}:${gateway.port}/v2/uploads/`, replica } : null;
  }
  const thingsAsker = (req) => (behindProxy ? addressKey(req.headers['x-forwarded-for']) : null);   // #2543
  /** #10497: a world's llms.txt lines about its things, with its places named when they are read within `waitMs`. */
  async function thingsAbout(req, w, waitMs = cfg.thingsAboutMs ?? 5000) {
    const world = thingsWorld(w);
    if (!world) return [];
    let timer; const late = new Promise((ok) => { timer = setTimeout(ok, waitMs, null); });
    const got = await Promise.race([thingsReader.list(world, thingsAsker(req)).catch(() => null), late]);
    clearTimeout(timer);
    return got ? got.lines ??= thingsLines(world.url, got.things) : thingsLines(world.url);   // the lines are made once for each read
  }
  async function worldThingsRoute(req, res, slug, rest) {
    const file = rest === '/things.json' ? null : /^\/things\/([^/]{1,200})\.glb$/.exec(rest)?.[1];
    if (file === undefined || (req.method !== 'GET' && req.method !== 'HEAD')) return false;
    const w = await worldAt(slug), world = thingsWorld(w);
    if (!world) return false;
    if (isUnlisted(w)) { json(res, 404, { ok: false, code: 'world.unlisted' }); return true; }
    const { url } = world, open = { 'access-control-allow-origin': '*' }, who = thingsAsker(req);   // any page may load them, as any viewer may
    try {
      const { things, readAt } = await thingsReader.list(world, who);
      if (file === null) { json(res, 200, thingsJson(things, { name: world.name, url, readAt }), { ...open, 'cache-control': 'public, max-age=60' }); return true; }
      const { by, names } = addresses(things), hit = by.get(slugOf(file));
      if (!hit) { json(res, 404, { ok: false, code: 'things.unknown', message: `Nothing here is called ${slugOf(file) || 'that'}. These places are: ${[...names].filter(([v]) => v.outline).map(([, n]) => n).join(', ') || 'none'}. Every thing is in ${url}things.json.` }, open); return true; }
      if (hit.kind) { res.writeHead(302, { ...open, location: `${wp(w.slug)}/v2/uploads/${hit.kind.model}`, 'cache-control': 'no-cache' }).end(); return true; }
      const got = await thingsReader.glb(world, hit.place, partsOf(things, hit.place), who), etag = `"${got.etag}"`, left = got.left.reduce((n, x) => n + x.count, 0);
      const head = { ...open, etag, 'cache-control': 'public, max-age=60', 'access-control-expose-headers': 'x-left-out', ...(left ? { 'x-left-out': `${left}; see things.json` } : {}) };
      if (req.headers['if-none-match'] === etag) { res.writeHead(304, head).end(); return true; }
      res.writeHead(200, { ...head, 'content-type': 'model/gltf-binary', 'content-length': got.bytes.length, 'content-disposition': `inline; filename="${names.get(hit.place)}.glb"` }).end(req.method === 'HEAD' ? undefined : got.bytes);
    } catch (e) {
      if (!e?.code || !e.status) throw e;
      json(res, e.status, { ok: false, code: e.code, message: e.message }, { ...open, 'cache-control': 'no-store', ...(e.retryS ? { 'retry-after': String(e.retryS), 'access-control-expose-headers': 'retry-after' } : {}) });
    }
    return true;
  }
  /** A world page (`html` of `meta`): at once, or on a Soul's path once its name is read or the bound has passed. */
  const sendPage = (req, res, w, meta, render, head) => {
    const send = (m) => { const body = Buffer.from(render(m)); res.writeHead(200, { ...head, 'content-length': String(body.length) }).end(req.method === 'HEAD' ? undefined : body); };
    if (!meta.soul) return send(meta);
    void withSoulName(w, meta).then(send, () => send(meta)).catch(() => { if (!res.headersSent) res.writeHead(500).end(); });
  };
  const marsWebDir = cfg.marsWebDir ?? (existsSync(join(root, '.lane/mars-web')) ? join(root, '.lane/mars-web') : undefined);
  const log = cfg.log ?? ((s) => console.log(`[launcher] ${s}`));
  const flood = process.env.SIM_FLOOD === '0' ? () => null : launcherFlood({ log, limits: cfg.floodLimits });   // P2 coarse ceiling, see flood.mjs
  // lane L1, LOAD-CONTRACT §2b: exact ceilings on the Soul API per address, Soul, account and world (registry `limits`)
  const ceilings = soulCeilings({ limitsFor: (slug) => ({ ...(cfg.soulLimits ?? {}), ...(registry.get(slug)?.limits ?? {}) }), log });
  const errors = clientErrors({ dir: join(dataDir, 'client-errors'), build: BUILD, log, limits: cfg.clientErrorLimits });   // lane ERR, client-errors.mjs
  const feed = platformFeed({ dataDir, log, shipped: shippedFrom(join(webDir, 'changelog.html')) });   // #1876: the platform feed, feed.mjs; #6353: only releases that shipped
  const usage = usageRollup({ dataDir, log, startMs: cfg.usageStartMs, everyMs: cfg.usageEveryMs });   // #1942: <data>/usage.sqlite, usage.mjs
  const origin = `http://127.0.0.1:${port}`;
  const publicOrigin = (cfg.publicOrigin ?? origin).replace(/\/$/, '');
  const authEnvFile = cfg.authEnvFile ?? process.env.SIM_AUTH_ENV_FILE;
  const prod = { ...productionSettings({ ...cfg, authEnvFile, range }, origin), build: BUILD };
  const auth = clerkAuth(authEnvFile, dataDir, publicOrigin, cfg);
  const MAX_WORLDS = prod.maxWorlds;
  const behindProxy = publicOrigin !== origin;
  const B = prod.base, wp = (slug) => `${B}/w/${slug}`;
  const oldRoot = cfg.oldWorldsRoot === true;
  if (oldRoot && B) throw new Error('launcher: --old-worlds-root serves the original worlds at the site root; drop --base');
  if (oldRoot && !authEnvFile) throw new Error('launcher: --old-worlds-root needs --auth-env (the original worlds sign in with Clerk)');
  const redirects = oldRoot ? redirectSwitch(join(dataDir, 'redirects.json'), log) : null;
  const registry = new Registry(dataDir, { keep: true, log });
  // #4986: the web build's files as a set the asset CDN can hold whole; the routed page loads its code from the CDN once
  // the launcher has seen that set's marker there (cutover.mjs `appCdn`). `cfg.edgeFetch` stands in for fetch in tests.
  const webFiles = appFiles(webDir);
  const looks = lookSwitch({ log, ...(cfg.lookSwitchFile ? { file: cfg.lookSwitchFile } : {}) });   // a world's new look on or off without a release (look-switch.mjs)
  const cutover = cutoverFence({ binding: cfg.cutoverBinding, keep: join(dataDir, 'cutover-binding.json.kept'), log, ...(cfg.cutoverBindingFile ? { file: cfg.cutoverBindingFile } : {}), ...(cfg.edgeFetch ? { fetcher: cfg.edgeFetch } : {}), appSet: () => webFiles()?.set ?? null });
  /** D2b (0.134): a registry world its binding routes to the new engine (switched): the launcher never starts, wakes or
   *  keeps its old process; its page, views and reads are answered here (oldCold). A world turned back is old again. */
  const moved = (w) => !!w && !w.routeOnly && !!cutover?.v2Stream(w);
  /** Handover state (keeper.mjs): 'active' → 'preparing' → 'retired' (or back to 'active' when the next one fails). */
  let phase = 'active', retiredTo = null, gate = null;
  const createLimit = cfg.createLimit ?? Infinity, made = new Map(), issued = new Map();   // issued (W1): key → {slug, at} of creates begun here
  /** #2538: free MB on the data disk, read at most every 30 s (cfg.diskFreeMb: tests' fake reading); low under --disk-min-free-mb. */
  const diskMinFreeMb = cfg.diskMinFreeMb ?? 0, diskFree = cfg.diskFreeMb ?? (() => { const s = statfsSync(dataDir); return Math.floor(Number(s.bavail) * Number(s.bsize) / 1048576); });
  let diskSeen = { at: -Infinity, mb: Infinity };
  const diskLow = () => { if (!(diskMinFreeMb > 0)) return false; if (Date.now() - diskSeen.at >= 30_000) { let mb = Infinity; try { mb = diskFree(); } catch { /* unreadable: not low */ } diskSeen = { at: Date.now(), mb }; } return diskSeen.mb < diskMinFreeMb; };
  // #2541: what a spike needs exported (metrics.mjs): worlds created here since start, and this process's own loop delay
  let worldsCreated = 0; const loopDelay = monitorEventLoopDelay({ resolution: 20 }); loopDelay.enable();
  const launcherGauges = () => {
    const p99 = loopDelay.count ? loopDelay.percentile(99) / 1e6 : null; loopDelay.reset();   // ns → ms, since the previous scrape
    let disk = null; try { const s = statfsSync(dataDir); disk = { free: s.bavail * s.bsize, size: s.blocks * s.bsize }; } catch { /* left out: "no data", not 0 */ }
    return { loopDelayP99Ms: p99, worldsCreated, diskFreeBytes: disk?.free, diskSizeBytes: disk?.size };
  };
  /** What the launcher sees go past, per world (not persisted beyond the registry's own fields). */
  const seen = new Map();
  const seenOf = (slug) => { let s = seen.get(slug); if (!s) { s = { looks: registry.get(slug)?.looks ?? 0, lastLookAt: registry.get(slug)?.lastLookAt ?? null, agentSeenAt: registry.get(slug)?.agentSeenAt ?? null, previews: [] }; seen.set(slug, s); } return s; };
  // ---------- reads
  /** The Souls the world list shows. A world the new engine runs: the Souls in it now, from the directory's world list
   *  (its row's `souls`, the world's own count, at most 30 s old there; asked at most every 10 s here), else none: the
   *  registry's figure is the old engine's (26 Nov), as is its "things" (`entities`), so a moved world lists none. Any
   *  other world: the old process's last count. */
  const soulsOf = (w) => {
    const v2 = w.routeOnly ? w.slug : cutover?.v2World(w);   // (moved: one read of the routes file)
    if (!v2) return w.souls ?? null;
    const n = directory.rows.get(v2)?.souls;
    return Number.isSafeInteger(n) && n >= 0 ? n : null;
  };
  /** #6808: the started joint activities with two or more members the world list shows, as `souls`: a world the new
   *  engine runs, its directory row's `activities` (counted by its stream every 10 s, at most 30 s old there); any
   *  other world, none (the old engine does not count them). */
  const activitiesOf = (w) => {
    const v2 = w.routeOnly ? w.slug : cutover?.v2World(w);
    const n = v2 ? directory.rows.get(v2)?.activities : null;
    return Number.isSafeInteger(n) && n >= 0 ? n : null;
  };
  /** #6381: whether a world the new engine runs answers at its gateway (its route's host and port, cutover.mjs
   *  `gatewayAt`; #6537: its machine's listed address when it is on another), by `host:port`: `{ ok, at, flight }`. Any HTTP answer is one; a refused, reset or silent connection (1.5 s)
   *  is none. Asked at most every `gatewayLookMs` (10 s) per port, whatever the page asks. */
  const GATEWAY_LOOK_MS = cfg.gatewayLookMs ?? 10_000, gatewayLooks = new Map();
  const gatewayKey = (to) => `${to.host}:${to.port}`;
  function lookGateway(to) {
    let g = gatewayLooks.get(gatewayKey(to));
    if (!g) gatewayLooks.set(gatewayKey(to), g = { ok: null, at: -Infinity, flight: null });
    if (!g.flight && Date.now() - g.at >= GATEWAY_LOOK_MS) {
      g.at = Date.now();
      g.flight = fetch(`http://${gatewayKey(to)}/`, { redirect: 'manual', signal: AbortSignal.timeout(1500) })
        .then((r) => { r.body?.cancel().catch(() => {}); return true; }, () => false)
        .then((ok) => { g.ok = ok; g.at = Date.now(); g.flight = null; });
    }
    // the first answer is waited for; after it, the last one is shown while the next is asked
    return g.ok === null ? g.flight : null;
  }
  /** Asks the gateways of `worlds` that the new engine runs (moved or route-only), once each port is due. */
  const lookGateways = (worlds) => Promise.all(worlds.filter(oldCold).map((w) => { const to = cutover?.gatewayAt(w); return to ? lookGateway(to) : null; }));
  /** #6381: a new-engine world's `status` and `state` in the world list: `running` while its gateway answers, else
   *  `not-answering` (stopped, or its route names no gateway here). Never a constant: the list once said `running` of
   *  every moved world, whatever its state. */
  const v2Status = (w) => {
    const to = cutover?.gatewayAt(w), ok = to ? gatewayLooks.get(gatewayKey(to))?.ok === true : false;
    const st = ok ? 'running' : 'not-answering';
    return { status: st, state: st };
  };
  /** What is shown of a registry world as a process: none runs here (a world the new engine runs says its own, v2Status). */
  const NO_PROCESS = Object.freeze({ status: 'stopped', state: 'unloaded' });
  const describe = (w) => {
    const t = templateList({ all: true }).find((x) => x.id === w.template);
    const twin = registry.worlds.some((x) => x !== w && sameName(x.name, w.name)), v2 = moved(w);
    return { nameTag: twin ? w.slug : null, claimable: w.claimable !== false, unlisted: isUnlisted(w), key: w.slug, worldKey: w.slug, slug: w.slug, name: w.name, basePath: wp(w.slug), configPath: `${wp(w.slug)}/v1/config`, url: auth ? `${wp(w.slug)}/` : `${wp(w.slug)}/?dev=1`, template: w.template, templateName: NEW_ENGINE_TITLES[w.template]?.name ?? t?.name ?? w.template, createdAt: w.createdAt, owner: w.owner ?? null, god: w.god ?? false, entities: v2 ? null : w.entities ?? null, seq: v2 ? null : w.seq ?? null, souls: soulsOf(w), activities: activitiesOf(w), timeZone: w.timeZone ?? null, godName: w.god ? (w.godName ?? null) : null, ...thumbView(w), ...NO_PROCESS, restarts: 0, ...(v2 ? { ...v2Status(w), engine: 'new' } : {}) };   // #2233 A3: state; status kept for old readers; D2b: a moved world is on the new engine, as a world with no old twin: #6381 its status its gateway's, its seq none (the registry's is the old engine's)
  };
  /** #8156: a template's one-line description: the plain one the New world dialog shows, else its genesis file's. */
  const templateDescription = (id) => (id ? NEW_ENGINE_TITLES[id]?.description || templateList({ all: true }).find((t) => t.id === id)?.description || '' : '');
  /** With no table of the new engine's worlds ever read, a list would be wrong and look right. */
  const UNREAD = [{ ok: false, code: 'cutover.activation-unavailable', message: 'The list of worlds cannot be read just now. Try again in a minute.' }, { 'retry-after': '30', 'cache-control': 'no-store' }];
  async function worldsJson() {
    // D2: the directory names the worlds with no old twin, and counts the Souls in every world the new engine runs; the
    // list waits for it only until it has answered once; null while nothing can be listed for want of that answer
    const asked = cutover?.routeOnly().length || registry.worlds.some(moved) ? directoryWorlds() : null;
    if (!directory.answered) await asked;
    // each world's count once (the sort compares many times, and a moved world's is a read of the routes file)
    const all = [...registry.worlds, ...routeOnlyWorlds()], souls = new Map(all.map((w) => [w, soulsOf(w)]));
    const shown = publicWorlds(all, (w) => souls.get(w));
    if (!shown.length && all.some((w) => w.listingUnknown)) return null;
    await lookGateways(shown);
    return { contract: 'local-worlds/1', launcher: 'world-launcher/1', worlds: shown.map((w) => (w.routeOnly ? describeRouteOnly(w) : describe(w))), templates: offeredTemplates(), ...(v2CreateOn() ? { createAsk: true } : {}), limits: { maxWorlds: MAX_WORLDS, maxRunning: prod.maxRunning, childPorts: range }, auth: auth ? auth.public : { provider: 'dev' } };
  }

  const safeOwner = (slug) => { try { return worldOwner(slug); } catch { return null; } };
  /** Worlds being archived right now: no request may wake them again. */
  const closing = new Set();

  // ---------- who is asking (for the owner's own operations)
  /** The signed-in account behind an Authorization header: Clerk's, verified here; the local dev sign-in owns no world of the registry. */
  async function whoIs(authorization) {
    if (!/^Bearer\s+\S+/i.test(authorization ?? '')) return null;
    return auth ? verifiedCreator(authorization, auth.child, publicOrigin, root) : null;
  }
  /** {account, via, cobuilder?}: a god token of this world (the owner's agent, or a co-builder's), or a signed-in person. */
  async function actorOf(w, authorization) {
    const tok = /^Bearer\s+(god_\S+)$/i.exec(authorization ?? '')?.[1];
    if (tok) {
      const label = tokenLabel(join(registry.worldDir(w.slug), 'sim.db'), worldIdOf(w), tok);
      if (label === null) return null;
      const co = /^cobuilder:([^:]+):/.exec(label);
      return co ? { account: co[1], via: 'token', cobuilder: true } : { account: safeOwner(w.slug), via: 'token' };
    }
    const id = await whoIs(authorization);
    return id ? { account: id, via: 'session' } : null;
  }
  const isOwner = (w, a) => !!a?.account && !a.cobuilder && a.account === safeOwner(w.slug);

  // ---------- archive-first delete (H4): the owner (their browser or their own agent) or the operator
  async function archive(w, by, reason) {
    closing.add(w.slug);
    try { const r = archiveWorld({ registry, dataDir }, w.slug, by, reason); seen.delete(w.slug); log(`archived ${w.slug} → ${r.archive} (by ${by})`); return [200, { ok: true, ...r }]; }
    finally { closing.delete(w.slug); }
  }
  // Gene 2026-10-16: one god per world; co-builders are off unless asked for (--cobuilders or SIM_COBUILDERS=1).
  const cobuilders = cfg.cobuilders ?? process.env.SIM_COBUILDERS === '1';
  // lane DASH: the site owner's health page (health-dash.mjs)
  const dash = healthDash({ dataDir, build: BUILD, base: B, registry, errors, ceilings, hostHealth: () => hostHealth(dataDir), auth, worldsMemMb: prod.worldsMemMb,
    verify: (a) => (auth ? verifiedCreator(a, auth.child, publicOrigin, root) : Promise.resolve(null)), worldOwner: safeOwner });
  const overview = ownerOverview({ dataDir, auth, base: B, allowed: dash.allowed });
  const handoff = makeHandoff({ registry, dataDir, wp, publicOrigin, actorOf, isOwner, closing, log, cobuilders });
  async function ownerArchive(w, body, authorization) {
    const a = await actorOf(w, authorization);
    if (!isOwner(w, a)) return [403, { ok: false, code: 'forbidden', message: "only this world's owner (or the site admin) may archive it" }];
    if (body?.confirm !== w.slug) return [400, { ok: false, code: 'confirm', message: `send {"confirm":"${w.slug}"} to archive this world` }];
    return archive(w, a.account, body?.reason);
  }

  // ---------- create
  // ---------- operator (direct loopback only)
  /** The god of a world, read from its own store (read-only), or null. */
  function worldOwner(slug) {
    const file = join(registry.worldDir(slug), 'sim.db');
    if (!existsSync(file)) return null;
    const db = new DatabaseSync(file, { readOnly: true });
    try { const r = db.prepare('SELECT body FROM world_meta_v1 WHERE world_id=?').get(worldIdOf(registry.get(slug))); return r ? JSON.parse(r.body).owner ?? null : null; }
    finally { db.close(); }
  }
  /** Site admin: mark a world claimable or not (only matters while it has no god). */
  function opSetClaimable(body) {
    const w = registry.get(typeof body?.slug === 'string' ? body.slug : '');
    if (!w) return [404, { ok: false, code: 'not-found', message: 'no world by that slug' }];
    if (typeof body?.claimable !== 'boolean') return [400, { ok: false, code: 'invalid', message: 'claimable: true or false' }];
    registry.update(w.slug, { claimable: body.claimable });
    log(`${w.slug} is ${body.claimable ? 'claimable again' : 'not claimable'} (operator)`);
    return [200, { ok: true, slug: w.slug, claimable: body.claimable, hasGod: !!safeOwner(w.slug) }];
  }
  /** Site admin or the world's owner: list the world on the public homepage or not (its URL keeps working either way). */
  function setUnlisted(w, unlisted, by) {
    if (typeof unlisted !== 'boolean') return [400, { ok: false, code: 'invalid', message: 'unlisted: true or false' }];
    registry.update(w.slug, { unlisted });
    log(`${w.slug} is ${unlisted ? 'unlisted' : 'listed'} (${by})`);
    return [200, { ok: true, slug: w.slug, unlisted }];
  }
  /** #8240: an old world's flag is its registry row's; a world with no old twin (routeOnlyWorld) has no row here, and
   *  its flag is its directory row's, set by the directory's operator switch (`POST /v1/worlds/operator/settings`,
   *  answered only on the directory's own machine, as this launcher asks it), then read back as the owner's is. */
  async function opSetUnlisted(body) {
    const slug = typeof body?.slug === 'string' ? body.slug : '';
    const w = registry.get(slug);
    if (w) return setUnlisted(w, body?.unlisted, 'operator');
    const v2 = routeOnlyWorld(slug);
    if (!v2) return [404, { ok: false, code: 'not-found', message: 'no world by that slug' }];
    if (typeof body?.unlisted !== 'boolean') return [400, { ok: false, code: 'invalid', message: 'unlisted: true or false' }];
    let r, d;
    try {
      r = await fetch(`${directoryUrl}/v1/worlds/operator/settings`, { method: 'POST', signal: AbortSignal.timeout(3000),
        headers: { 'content-type': 'application/json' }, body: JSON.stringify({ world: v2.slug, unlisted: body.unlisted }) });
      d = await r.json().catch(() => ({}));
    } catch { return [503, { ok: false, code: 'directory.unreachable', message: 'The world list cannot be changed just now; try again.' }]; }
    if (r.status !== 200 || typeof d?.world?.name !== 'string')
      return [r.status === 404 ? 404 : 503, { ok: false, code: r.status === 404 ? 'not-found' : 'directory.unavailable', refused: d?.refused ?? null, message: `the directory did not set it: ${d?.refused ?? r.status}` }];
    await directory.asking;
    directory.rows.set(v2.slug, { ...d.world, unlisted: body.unlisted });
    directory.at = 0; await directoryWorlds();
    log(`${v2.slug} is ${body.unlisted ? 'unlisted' : 'listed'} (operator, in the directory)`);
    return [200, { ok: true, slug: v2.slug, unlisted: body.unlisted }];
  }
  async function ownerSetUnlisted(w, body, authorization) {
    const a = await actorOf(w, authorization);
    if (!isOwner(w, a)) return [403, { ok: false, code: 'forbidden', message: "only this world's owner (or the site admin) may list or unlist it" }];
    return setUnlisted(w, body?.unlisted, a.account);
  }
  // #887: the world's picture on the list. Who is asking is settled without the world's process: a god token and the
  // owner are read from its database, a Clerk session is verified here, and a local dev sign-in "dev:<name>" is the
  // account dev:<name> exactly as the world's dev auth makes it (apps/server/src/auth.ts). A sleeping world stays asleep.
  const thumbRate = thumbnailRate(cfg.thumbnailRate);
  async function quietActorOf(w, authorization) {
    if (/^Bearer\s+god_\S+$/i.test(authorization ?? '')) return actorOf(w, authorization);
    const tok = /^Bearer\s+(\S+)$/i.exec(authorization ?? '')?.[1];
    if (!tok) return null;
    if (auth) { const id = await verifiedCreator(authorization, auth.child, publicOrigin, root); return id ? { account: id, via: 'session' } : null; }
    return tok.startsWith('dev:') && tok.length > 4 ? { account: `dev:${tok.slice(4, 40)}`, via: 'session' } : null;
  }
  // #2466: the homepage's My Souls: the signed-in account's Souls in every world here, read from each world's own store (a
  // sleeping world stays asleep). A running world's own /v1/me gives its current photo (an uploaded one outranks the portrait).
  async function mySouls(authorization) {
    const tok = /^Bearer\s+(\S+)$/i.exec(authorization ?? '')?.[1];
    if (!tok || tok.startsWith('god_')) return null;
    const account = auth ? await verifiedCreator(authorization, auth.child, publicOrigin, root) : tok.startsWith('dev:') && tok.length > 4 ? `dev:${tok.slice(4, 40)}` : null;
    if (!account) return null;
    const all = registry.worlds.filter((w) => !w.fork && !closing.has(w.slug));
    // MS (0.132.1): a moved world's Souls are the new engine's, listed by its directory; its old store is not read
    const moved = new Map(all.flatMap((w) => { const v2 = cutover?.v2World(w); return v2 ? [[v2, w]] : []; }));
    const worlds = all.filter((w) => ![...moved.values()].includes(w));
    // #9693: and those of a world with no old twin, running or archived; an archived one says so, and is named as the
    // directory last listed it (it lists no archived world), else by its address
    const made = cutover?.routeOnly() ?? [], gone = new Set(cutover?.archived() ?? []);
    if ((made.length || gone.size) && !directory.at) await directoryWorlds();
    for (const w of made.map(routeOnlyWorld)) if (w) moved.set(w.slug, w);
    for (const slug of gone) moved.set(slug, { slug, name: directory.rows.get(slug)?.label?.trim?.() || slug, ...moved.get(slug), archived: true });
    const newEngine = moved.size ? movedSouls(tok, moved) : Promise.resolve({ souls: [], whole: true });
    const answer = async (here) => { const { souls: there, whole } = await newEngine; return { souls: [...here, ...there], whole }; };
    const opts = { file: (w) => join(registry.worldDir(w.slug), 'sim.db'), worldId: worldIdOf, url: (w) => describe(w).url,
      photo: (w, id, hash) => `${B}/__sim/soul-photo/${w.slug}/${encodeURIComponent(id)}/${hash}.png` };
    return answer(accountSouls(worlds, account, opts));
  }
  // MS (0.132.1): the directory's list of the person's own Souls (`POST /v1/account/souls`), asked with their own sign-in
  // as the directory checks it (a local dev sign-in as its test person, as the page's view-token exchange does), so it
  // answers that account's Souls and no one else's. `moved` maps a new-engine world name to its launcher world, or to
  // `{ slug, name }` (and `archived`) of a world with no old twin. `whole` (#9875): false when the directory could not say
  // which Souls there are, so that none listed is not read as none owned.
  const directoryUrl = (cfg.v2DirectoryUrl ?? process.env.SOULS_V2_DIRECTORY ?? 'http://127.0.0.1:7310').replace(/\/$/, '');   // the install's (v2/docs/runbook/install.md)
  async function movedSouls(tok, moved) {
    const dev = !auth && tok.startsWith('dev:');
    try {
      const r = await fetch(`${directoryUrl}/v1/account/souls`, { method: 'POST', signal: AbortSignal.timeout(3000),
        headers: { 'content-type': 'application/json', ...(dev ? {} : { authorization: `Bearer ${tok}` }) }, body: JSON.stringify(dev ? { test_person: tok.slice(4, 40) } : {}) });
      const d = await r.json();
      if (r.ok && Array.isArray(d?.souls)) return { souls: directorySouls(d.souls, moved, (w) => (auth ? `${wp(w.slug)}/` : `${wp(w.slug)}/?dev=1`)), whole: true };
      // a 401 is a sign-in the directory does not take (any more); these two are its own trouble, answered so too (route.rs)
      return { souls: [], whole: r.status === 401 && !['store', 'no-provider'].includes(d?.refused) };
    } catch { return { souls: [], whole: false }; }   // unreachable, or too slow: every other world's Souls are listed still
  }
  /** A world the new engine runs: the signed-in person's agents (the page's "your agents", join-api.ts) are the directory's
   *  account logins (account.rs: POST /v1/account/agents, POST /v1/account/agents/<id>/revoke), asked there with their own
   *  sign-in as movedSouls asks; the page's GET list and POST revoke keep their old shape and paths. */
  async function movedAgents(req, res, rest) {
    if (req.method !== (rest === '/v1/account/agents' ? 'GET' : 'POST')) { json(res, 405, { ok: false, code: 'method', message: 'Method not allowed.' }, { 'cache-control': 'no-store' }); return; }
    const tok = /^Bearer\s+(\S+)$/i.exec(req.headers.authorization ?? '')?.[1], dev = !auth && !!tok?.startsWith('dev:');
    if (!tok) { json(res, 401, { ok: false, code: 'signin-required', message: 'Sign in first.' }, { 'cache-control': 'no-store' }); return; }
    try {
      const r = await fetch(`${directoryUrl}${rest}`, { method: 'POST', signal: AbortSignal.timeout(3000),
        headers: { 'content-type': 'application/json', ...(dev ? {} : { authorization: `Bearer ${tok}` }) }, body: JSON.stringify(dev ? { test_person: tok.slice(4, 40) } : {}) });
      res.writeHead(r.status, { 'content-type': 'application/json', 'cache-control': 'no-store' }).end(await r.text());
    } catch { json(res, 503, { ok: false, code: 'directory.unreachable', message: 'Your agents cannot be read just now; try again.' }, { 'retry-after': '5', 'cache-control': 'no-store' }); }
  }
  /** #6340: a god's handoff and archive and a creator's welcome words and visitors (cutover.mjs DIRECTORY_WORLD_ROUTES),
   *  posted to the site's root, are the directory's. The front door routes them there; when its file lacks them, they
   *  reach here and are passed on as they came (body and Authorization), the directory's status and JSON returned
   *  unchanged. The directory checks the sign-in and who the creator is; this adds nothing and decides nothing. */
  async function relayDirectoryWorld(req, res, path) {
    const v2 = { 'cache-control': 'no-store', 'x-souls-system': 'v2' };
    if (req.method !== 'POST') { json(res, 405, { refused: 'method' }, { ...v2, allow: 'POST' }); return; }
    const chunks = []; let n = 0;
    for await (const c of req) { n += c.length; if (n > 4096) { json(res, 413, { refused: 'too-large' }, v2); return; } chunks.push(c); }
    try {
      const r = await fetch(`${directoryUrl}${path}`, { method: 'POST', signal: AbortSignal.timeout(3000), body: Buffer.concat(chunks, n),
        headers: { 'content-type': req.headers['content-type'] ?? 'application/json', ...(req.headers.authorization ? { authorization: req.headers.authorization } : {}) } });
      res.writeHead(r.status, { 'content-type': r.headers.get('content-type') ?? 'application/json', ...v2, 'x-robots-tag': NOINDEX }).end(Buffer.from(await r.arrayBuffer()));
    } catch { json(res, 502, { refused: 'directory-unreachable' }, { ...v2, 'retry-after': '5' }); }
  }
  /** A world the new engine runs: the page's sign-in check (ClerkBridge, GET /v1/account/session -> {accountId, issuer,
   *  subject}) is the directory's (`POST /v1/account/session`, which verifies the token and answers {account}); the
   *  issuer and subject are the verified token's own. Without it a signed-in person stayed "Sign in" (24 Nov). */
  async function movedSession(req, res) {
    if (req.method !== 'GET') { json(res, 405, { ok: false, code: 'method', message: 'Method not allowed.' }, { 'cache-control': 'no-store' }); return; }
    const tok = /^Bearer\s+(\S+)$/i.exec(req.headers.authorization ?? '')?.[1];
    if (!tok || (!auth && tok.startsWith('dev:'))) { json(res, 401, { ok: false, code: 'account-signin-required', message: 'Sign in first.' }, { 'cache-control': 'no-store' }); return; }
    try {
      const r = await fetch(`${directoryUrl}/v1/account/session`, { method: 'POST', signal: AbortSignal.timeout(3000), headers: { 'content-type': 'application/json', authorization: `Bearer ${tok}` }, body: '{}' });
      const body = await r.json().catch(() => null);
      if (!r.ok || typeof body?.account !== 'string') { json(res, r.status === 401 ? 401 : 503, { ok: false, code: body?.refused ?? 'directory.unreachable', message: 'Sign in first.' }, { 'cache-control': 'no-store' }); return; }
      const claims = JSON.parse(Buffer.from(tok.split('.')[1] ?? '', 'base64url').toString('utf8'));   // verified by the directory just now
      json(res, 200, { accountId: body.account, issuer: claims.iss, subject: claims.sub }, { 'cache-control': 'no-store' });
    } catch { json(res, 503, { ok: false, code: 'directory.unreachable', message: 'Signing in is not possible just now; try again.' }, { 'retry-after': '5', 'cache-control': 'no-store' }); }
  }
  /** A world with no old twin (a created world, D2): its owner lists or unlists it with the request an old world's owner
   *  makes (`POST /__sim/worlds/<slug>/unlisted`, {unlisted}), answered before the fence (which refuses a routed world's
   *  writes) by the directory, which owns its row (`POST /v1/worlds/settings`), asked with their own sign-in as
   *  createOnNewEngine asks it (a local dev sign-in as its test person). Only its creator may: the directory says who
   *  that is. The list here shows the change at once. Live, 26 Nov: this was 409 world.new-engine and it stayed listed. */
  async function routeOnlyUnlisted(req, res, w) {
    const answer = (status, body) => json(res, status, body, { 'cache-control': 'no-store' });
    if (req.method !== 'POST') { answer(405, { ok: false, code: 'method', message: 'POST {unlisted: true|false}' }); return; }
    const tok = /^Bearer\s+(\S+)$/i.exec(req.headers.authorization ?? '')?.[1];
    if (!tok || (!auth && !/^dev:[^\s:]{1,36}$/.test(tok))) { answer(401, { ok: false, code: 'signin-required', message: 'Sign in as the world\'s creator first.' }); return; }
    const chunks = []; let n = 0;
    for await (const c of req) { n += c.length; if (n > 16_384) { answer(413, { ok: false, code: 'too-large' }); return; } chunks.push(c); }
    let body; try { body = JSON.parse(Buffer.concat(chunks).toString('utf8') || '{}'); } catch { answer(400, { ok: false, code: 'bad-json' }); return; }
    if (typeof body?.unlisted !== 'boolean') { answer(400, { ok: false, code: 'invalid', message: 'unlisted: true or false' }); return; }
    let r, d;
    try {
      r = await fetch(`${directoryUrl}/v1/worlds/settings`, { method: 'POST', signal: AbortSignal.timeout(3000),
        headers: { 'content-type': 'application/json', authorization: `Bearer ${auth ? tok : `test:${tok.slice(4)}`}` }, body: JSON.stringify({ world: w.slug, unlisted: body.unlisted }) });
      d = await r.json().catch(() => ({}));
    } catch { answer(503, { ok: false, code: 'directory.unreachable', message: 'The world list cannot be changed just now; try again.' }); return; }
    if (r.status !== 200 || typeof d?.world?.name !== 'string') {
      const [status, code, message] = r.status === 403 ? [403, 'forbidden', "only this world's creator may list or unlist it"] : r.status === 401 ? [401, 'signin-required', 'Sign in as the world\'s creator first.']
        : r.status === 404 ? [404, 'not-found', 'the directory has no world by that name'] : [503, 'directory.unavailable', 'The world list cannot be changed just now; try again.'];
      answer(status, { ok: false, code, refused: d?.refused ?? null, message }); return;
    }
    // the list's copy: the answer's row, then a fresh ask that starts after the write (one already asked may predate it)
    await directory.asking;
    directory.rows.set(w.slug, { ...d.world, unlisted: body.unlisted });
    directory.at = 0; await directoryWorlds();
    log(`${w.slug} is ${body.unlisted ? 'unlisted' : 'listed'} (its creator, in the directory)`);
    answer(200, { ok: true, slug: w.slug, unlisted: body.unlisted });
  }
  // D2 (0.134): a world with no old twin, one the routes file routes to the new engine and no binding binds (cutover.mjs
  // withRouteOnly). It has no registry row and no old process: the launcher serves its page (routeOnlyPage) and lists it.
  // Its name, template and unlisted flag come from the directory's world list (`GET /v1/worlds`, asked at most every
  // 10 s); while the directory has not answered, its slug names it, and it is on no list (listing.mjs), though its own
  // address answers. The list asked without a sign-in leaves an unlisted world out (directoryd list_for): once the
  // directory has answered, a world it leaves out is not listed here either, under the name it last gave (26 Nov: such
  // a world was listed again, under its slug).
  const directory = { at: 0, rows: new Map(), asking: null, answered: false };
  function directoryWorlds() {
    if (Date.now() - directory.at > 10_000 && !directory.asking) {
      directory.asking = fetch(`${directoryUrl}/v1/worlds?pictures=no`, { signal: AbortSignal.timeout(2000) }).then((r) => (r.ok ? r.json() : null))
        .then((j) => {
          if (!Array.isArray(j?.worlds)) return;
          const was = directory.rows;
          directory.rows = new Map(j.worlds.filter((x) => typeof x?.name === 'string').map((x) => [x.name, x]));
          for (const [name, row] of was) if (!directory.rows.has(name)) directory.rows.set(name, { ...row, unlisted: true });
          directory.answered = true;
          giveTimeZones();
        }, () => {})
        .finally(() => { directory.at = Date.now(); directory.asking = null; });
    }
    return directory.asking ?? Promise.resolve();
  }
  // #8253: the engine learns each world's time zone from its directory row, read at the world's start. Every world the
  // new engine runs gets the zone this registry holds by the directory's operator route (direct from this machine,
  // never through the proxy): at the launcher's start and whenever it reads the directory's list, as a fill (a row that
  // already names a zone, a creator's own choice, keeps it). Once per world and zone in a run; an unreachable or failing
  // directory is asked again at the next read. A New world on the new engine names its zone in its create.
  const zonesGiven = new Map();
  function giveTimeZone(world, timeZone) {
    if (!world || !isTimeZone(timeZone) || zonesGiven.get(world) === timeZone) return Promise.resolve();
    zonesGiven.set(world, timeZone);
    return fetch(`${directoryUrl}/v1/worlds/operator/time-zone`, { method: 'POST', signal: AbortSignal.timeout(3000),
      headers: { 'content-type': 'application/json' }, body: JSON.stringify({ world, time_zone: timeZone, fill: true }) })
      .then(async (r) => {
        if (r.ok) return;
        if (r.status >= 500) zonesGiven.delete(world);
        log(`${world}: its time zone ${timeZone} was not given to the directory: ${(await r.json().catch(() => ({}))).refused ?? r.status}`);
      }, () => { zonesGiven.delete(world); });
  }
  function giveTimeZones() {
    for (const w of registry.worlds) if (moved(w) && w.timeZone) void giveTimeZone(cutover?.v2World(w) ?? w.slug, w.timeZone);
  }
  giveTimeZones();
  function routeOnlyWorld(slug) {
    if (!slug || !SLUG_RE.test(slug) || registry.resolveSlug(slug) || !cutover?.routeOnly().includes(slug)) return null;
    void directoryWorlds();   // (at most every 10 s; this answer uses what the directory last said)
    const row = directory.rows.get(slug), made = Number(row?.made);
    return { slug, worldId: routeOnlyId(slug), routeOnly: true, name: typeof row?.label === 'string' && row.label.trim() ? row.label.trim() : slug,
      template: typeof row?.template === 'string' ? row.template : null, createdAt: Number.isFinite(made) && made > 0 ? (made < 1e12 ? made * 1000 : made) : 0,
      ...(typeof row?.unlisted === 'boolean' ? { unlisted: row.unlisted } : row ? {} : directory.answered ? { unlisted: true } : { listingUnknown: true }), god: typeof row?.creator === 'string' };   // unsaid: listing.mjs's rule
  }
  /** Waits for the directory's first answer, as the world list does: until then it is not known which worlds are listed.
   *  At most 2 s, and one ask in 10 s. */
  async function listingKnown() { let any = false; try { any = !!cutover?.routeOnly().length; } catch { /* no routes read yet */ } if (any && !directory.answered) await directoryWorlds(); }
  /** The world at `slug`, once its listing is known. */
  const worldAt = async (slug) => { if (!registry.get(slug)) await listingKnown(); return registry.get(slug) ?? routeOnlyWorld(slug); };
  const routeOnlyWorlds = () => (cutover?.routeOnly() ?? []).map(routeOnlyWorld).filter(Boolean);
  /** Whether a world is served without an old process: a world with no old twin, or (D2b, 0.134) a moved world, one its
   *  binding routes to the new engine, which has no old process. Its page is the
   *  launcher's own and its views the published ones, else none: the page draws it from its stream (0.135 W2, with the
   *  world's own defs since #4588), so nothing of it waits for, or wakes, an old process (cutover.mjs handle `cold`). */
  const oldCold = (w) => !!w && (!!w.routeOnly || moved(w));
  /** A world with no old twin as the world list shows it (the fields `describe` gives an old world's row). */
  const describeRouteOnly = (w) => ({ nameTag: null, claimable: false, unlisted: isUnlisted(w), key: w.slug, worldKey: w.slug, slug: w.slug, name: w.name,
    basePath: wp(w.slug), configPath: `${wp(w.slug)}/v1/config`, url: auth ? `${wp(w.slug)}/` : `${wp(w.slug)}/?dev=1`, template: w.template,
    templateName: NEW_ENGINE_TITLES[w.template]?.name ?? templateList({ all: true }).find((x) => x.id === w.template)?.name ?? w.template, createdAt: w.createdAt, owner: null, god: w.god,
    entities: null, seq: null, souls: soulsOf(w), activities: activitiesOf(w), timeZone: null, godName: null, ...thumbView(w), ...v2Status(w), restarts: 0, engine: 'new' });
  /** The page config of a world the new engine runs (routed, with or without an old twin), else null: every field an old
   *  world's config gives (apps/server http.ts configOf), from the launcher's sign-in, the registry (or the directory's
   *  row) and the route (cutover.mjs v2Fields), never from the old process. The page inlines it (routeOnlyPage) and the
   *  world's `/v1/config` answers it beside the served client's `soulClient` (cutover.mjs handle), so a page that reads
   *  the route gets what the inline config says. A moved world's old approvals and profile edits are refused (409, writes
   *  go to the new engine), so it names none (`accountApproval`, `soulProfile`: null). */
  function movedConfig(w) {
    const stream = cutover?.v2Stream(w);
    if (!stream) return null;
    const p = auth?.public, base = `${publicOrigin}${wp(w.slug)}`;
    return { authProvider: p ? 'clerk' : 'dev', authenticationOrigin: p ? publicOrigin : '', clerkPublishableKey: p?.clerkPublishableKey ?? '', clerkIssuer: p?.clerkIssuer ?? '',
      ...(p?.clerkSatellite ? { clerkSatellite: { domain: p.clerkSatellite.domain, signInUrl: p.clerkSatellite.signInUrl } } : {}), privyAppId: '',
      publicUrl: base, worldURL: base, instructionsURL: `${base}/instructions.md`, accountAuthRequired: !!p, accountApproval: null, soulProfile: null,
      worldId: w.routeOnly ? w.worldId : worldIdOf(w), worldKey: w.slug, worldEngine: true, worldName: w.name ?? w.slug,
      worldPath: wp(w.slug), authReady: true, devAuth: !p, inviteRequired: false, build: BUILD, v2Stream: stream, ...(cutover.v2Fields(w) ?? {}), ...looks.of(w.slug) };
  }
  /** D2: the page of a world with no old twin: the old page (the web build's index.html) with the world's own title and
   *  links, and the inline config an old world wrote (its name, path, sign-in) with the new engine's fields (cutover.mjs
   *  v2Fields). The page then reads the stream and draws from it alone (0.135 W2); there is no old view to read.
   *  24 Nov: also the page of a world routed to the new engine (its registry id and name; D2b: always, a crawler's too),
   *  so a moved world's page never waits for, or wakes, its old process; its views are the published ones, else the
   *  stream's (cutover.mjs handle, `cold`). */
  function routeOnlyPage(req, res, w, rest) {
    if (req.method !== 'GET' && req.method !== 'HEAD') return false;
    if (!(rest === '/' || rest === '/index.html' || soulPathId(rest) || pageAsk(req, rest))) return false;
    const stream = cutover?.v2Stream(w);
    if (!stream) return false;
    let html; try { html = readFileSync(join(webDir, 'index.html'), 'utf8'); } catch { return false; }
    // 27 Nov: with the world's clock, so its first frame has the world's light (the old world server wrote it too)
    const config = movedConfig(w), head = { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-cache', 'x-souls-engine': 'new' };
    sendPage(req, res, w, pageMeta(w, w.slug, rest), (meta) => withWorldClock(withInlineConfig(withWorldMeta(html, meta), config), newEngineClock()),
      w.routeOnly ? { ...head, ...(isUnlisted(w) ? { 'x-robots-tag': NOINDEX } : {}) } : robotsOf(w.slug, head));
    return true;
  }
  /** 24 Nov: the page's polled old reads of a moved world whose old process sleeps (oldCold), in the shapes the old
   *  process gives (apps/server http.ts, god/routes.ts, god/context-views.ts), so none is a 404 (live: Mars's page
   *  logged one every poll, and its Explore said "Locations are temporarily unavailable"): visitors as a world without
   *  travel (`available: false`: the page stops asking, SoulTravel.tsx); seq from the published snapshot (the page then
   *  never resyncs for nothing, WorldEntityLayer.ts); context as Explore lists it, the places of the published snapshot (WorldContextViews.ts). */
  function coldRead(res, w, rest, url) {
    if (rest === '/v1/world/visitors') { json(res, 200, { contract: 'travel/1', world: worldIdOf(w), available: false, open: false, visitors: [], recent: [] }); return true; }
    // D2b: with no snapshot published, seq 0 (no entities): the page's heartbeat (WorldEntityLayer.ts) never resyncs on
    // it, and the poll is never a 404 (the release walk fails on any same-origin 404)
    if (rest === '/v1/world/seq') { json(res, 200, (w.routeOnly ? null : cutover?.publishedSeq(w)) ?? { seq: 0, entities: 0 }); return true; }
    if (rest !== '/v1/world/context') return false;
    // Explore's places, from the published snapshot (cutover.mjs snapshotPlaces), paged and searched as context-views.ts
    // pages them: 100 a page, a cursor naming its listing, 409 when the listing it names is gone.
    const pub = w.routeOnly ? null : cutover?.publishedPlaces(w);
    if (!pub) {
      // D2b: nothing published: a listing with no places (revision 0), "no places", never "temporarily unavailable"
      const q = url.searchParams.get('q'), ref = url.searchParams.get('ref');
      json(res, 200, { contract: 'world-context/1', revision: 0, listingRevision: createHash('sha256').update(JSON.stringify([w.routeOnly ? w.worldId : worldIdOf(w), 0, q, ref])).digest('hex'),
        source: 'authored-meaning', scope: ref ? 'exact' : q ? 'search-all' : 'semantic', targets: [], total: 0, nextCursor: null });
      return true;
    }
    const q = searchText((url.searchParams.get('q') ?? '').trim()), ref = url.searchParams.get('ref'), cursor = url.searchParams.get('cursor');
    // a search lists the places a newcomer means first (cutover.mjs searchPlaces)
    const found = (ref ? pub.places.filter((p) => p.target.ref === ref) : q ? searchPlaces(pub.places, q) : pub.places.filter((p) => p.shown)).map((p) => p.target);
    const listing = createHash('sha256').update(JSON.stringify([worldIdOf(w), pub.seq, q, ref, found.map((t) => t.ref)])).digest('hex');
    const at = cursor ? /^([a-f0-9]{64}):(\d+)$/.exec(cursor) : null;
    if (cursor && at?.[1] !== listing) { json(res, 409, { ok: false, code: 'context.changed', message: 'Meaning or listing access changed; start a fresh context query' }, { 'cache-control': 'no-store' }); return true; }
    const offset = at ? Number(at[2]) : 0, page = found.slice(offset, offset + 100);
    json(res, 200, { contract: 'world-context/1', revision: pub.seq, listingRevision: listing, source: 'authored-meaning', scope: ref ? 'exact' : q ? 'search-all' : 'semantic',
      targets: page, total: found.length, nextCursor: offset + page.length < found.length ? `${listing}:${offset + page.length}` : null }, { 'cache-control': 'no-store' });
    return true;
  }
  /** D2b: Explore's place pictures of a world with no old process (POST /v1/world/context/views {refs}), in
   *  god/context-views.ts's shape: the kept picture of a place as it is now (place-shots.mjs), else `unavailable` with
   *  `draw: 'page'`, and the page draws that place itself (WorldContextViews.ts drain; before 25 Nov every card stayed a
   *  generic house). At most 64 KB of body is read; anything unreadable is no refs. */
  async function noPictures(req, res, slug, w) {
    let body = '';
    try { for await (const c of req) { body += c; if (body.length > 65_536) break; } } catch { /* gone */ }
    let refs = [];
    try { const r = JSON.parse(body)?.refs; if (Array.isArray(r)) refs = r.filter((x) => typeof x === 'string' && x.length <= 256).slice(0, 64); } catch { /* no refs */ }
    json(res, 200, { views: shots.views(slug, refs, w.routeOnly ? null : cutover?.publishedPlaces(w)?.places) }, { 'cache-control': 'no-store' });
  }
  /** W1 (0.135): `/w/<slug>/v1/me` of a world with no old twin: who is signed in, as an old world's `/v1/me` names them
   *  (`me.userId`, `me.short`), so the page shows the visitor signed in. Their Souls there are the new engine's (the
   *  directory's My Souls), not listed here. Clerk: verified as the launcher's owner routes verify; locally, the dev
   *  sign-in's `dev:<name>`. */
  async function routeOnlyMe(res, authorization) {
    const tok = /^Bearer\s+(\S+)$/i.exec(authorization ?? '')?.[1];
    const id = !tok ? null : auth ? await verifiedCreator(authorization, auth.child, publicOrigin, root) : /^dev:[^\s:]{1,36}$/.test(tok) ? tok : null;
    if (!id) { json(res, 401, { ok: false, code: 'signin-required', message: 'Sign in first.' }, { 'cache-control': 'no-store' }); return; }
    let h = 2166136261; for (let i = 0; i < id.length; i++) { h ^= id.charCodeAt(i); h = Math.imul(h, 16777619); }   // apps/server ownerShort
    json(res, 200, { me: { userId: id, short: `u${(h >>> 0).toString(36)}`, souls: [] }, souls: [] }, { 'cache-control': 'no-store' });
  }

  // W1 (0.135): a signed-in person's New world, made on the new engine. With `v2Create` (on wherever a cutover binding
  // is in place; see v2CreateOn), POST /__sim/worlds asks the directory's create (`POST /v1/worlds`,
  // {key, name, template, label}) as that person, so the world is theirs from its name record on. Each request asks
  // with the token it carries and stays under a minute (a Clerk session token lives about 60 s; Cloudflare gives a
  // request 100 s), so a create that takes longer is resumable:
  // - the first ask carries the click's key, made by the page (`ask`, #9899; without one it is made here), and the world's
  //   address (slug) is chosen for it; every answer that is not final carries both. An `ask` sent again, its first answer
  //   lost, is the same create: the same address while this launcher remembers it, else the one the directory made for it;
  // - `world-starting` (placement forks the template, starts the world and registers its route), or a route not yet in
  //   the routes file, answers 202 `world.starting`: the page asks again with the same key and slug and a fresh token,
  //   and the directory answers that key with the same world (never a second one, never `<slug>-2`);
  // - `worlds-paused` (some minutes of a release, #9694) answers 503 `worlds.paused` with the key: the page says so and
  //   asks on;
  // - no answer, `store-unreachable` or `machine-unreachable` (its host agent restarts), is asked again with the same key within the request; still nothing: 503 with
  //   the key, as resumable as 202 (whether the world was begun is not known, so nothing says it was not);
  // - made and routed: 201, the world served at /w/<slug>/ and listed as a world with no old twin (D2).
  // On (Gene's yes, 24 Nov) wherever a cutover binding is in place, as on soul.game; off with --no-create-on-new-engine
  // or SOULS_V2_CREATE=0, and on without a binding only by --create-on-new-engine or SOULS_V2_CREATE=1.
  const v2CreateSet = cfg.v2Create ?? (process.env.SOULS_V2_CREATE ? process.env.SOULS_V2_CREATE === '1' : undefined);
  const v2CreateOn = () => v2CreateSet ?? !!cutover?.bound?.();
  const pause = (ms) => new Promise((r) => setTimeout(r, ms));
  const KEY_RE = /^[0-9a-f]{32}$/;
  /** A resume's {key, slug} is taken only as this launcher gave it back (`issued`), and, since `issued` does not survive
   *  a restart, only for an address the name's own create could have chosen: slugFor's base for the name (never a
   *  reserved or shadowing name) or base-N, and no old world's or archived world's. A made-up address is refused before
   *  the directory is asked. */
  function resumable(name, key, slug) {
    if (typeof key !== 'string' || !KEY_RE.test(key) || typeof slug !== 'string' || !SLUG_RE.test(slug)) return false;
    const known = issued.get(key);
    return !(known && known.slug !== slug) && couldBe(name, slug);
  }
  function couldBe(name, slug) {
    const base = slugFor(name), n = slug.startsWith(`${base}-`) ? slug.slice(base.length + 1) : null;
    if (slug !== base && !(n && /^[1-9][0-9]{0,3}$/.test(n) && Number(n) >= 2)) return false;
    return !registry.slugs().has(slug) && !archivedSlugs(dataDir).has(slug);
  }
  const transientAnswer = (r, d) =>!r || r.status === 502 || r.status === 504 || (r.status === 503 && ['store-unreachable', 'machine-unreachable'].includes(d.refused));
  async function createOnNewEngine(body, authorization) {
    const tok = /^Bearer\s+(\S+)$/i.exec(authorization ?? '')?.[1];
    if (!tok || (!auth && !/^dev:[^\s:]{1,36}$/.test(tok))) return [401, { ok: false, code: 'signin-required', message: 'sign in first: a new world belongs to whoever makes it' }];
    if (!cutover) return [503, { ok: false, code: 'creation.new-engine-unconfigured', message: 'This site has no new-engine routes file, so it cannot make a world on the new engine. Nothing was made.' }];
    const name = typeof body?.name === 'string' ? body.name.trim().replace(/\s+/g, ' ') : '';
    if (!name || name.length > 40) return [400, { ok: false, code: 'invalid', message: 'name: 1–40 characters' }];
    const template = typeof body?.template === 'string' && body.template ? body.template : 'empty';
    const resume = body?.key !== undefined || body?.slug !== undefined, ask = typeof body?.ask === 'string' && KEY_RE.test(body.ask) ? body.ask : null;
    // the page's own key with an address this launcher has since put right (its answer was lost): the right one
    if (ask && ask === body.key && issued.has(ask) && couldBe(name, issued.get(ask).slug)) body = { ...body, slug: issued.get(ask).slug };
    if (resume && !resumable(name, body.key, body.slug))
      return [400, { ok: false, code: 'invalid', message: 'key and slug: the ones a 202 or 503 answer for this world gave' }];
    let key = body?.key, slug = body?.slug;
    if (!resume) {
      await directoryWorlds();
      const taken = new Set([...registry.slugs(), ...archivedSlugs(dataDir), ...cutover.routeOnly(), ...directory.rows.keys()]);
      key = ask ?? randomBytes(16).toString('hex');
      const known = issued.get(key)?.slug;
      slug = known && resumable(name, key, known) ? known : slugFor(name, taken);
      if (ask) issued.set(key, { slug, at: issued.get(key)?.at ?? Date.now() });   // from now on: its answer may be lost
    }
    // #9899: an `ask` this launcher no longer remembers, its world made or begun: the name is taken by that world, so the
    // address above is another. The directory knows the key and refuses the other address; the creates of this name are
    // then asked for with the key, and it answers its own alone.
    const others = ask || resume ? [...new Set([...cutover.routeOnly(), ...directory.rows.keys()])].filter((n) => n !== slug && (directory.rows.get(n)?.label ?? name) === name && couldBe(name, n)).slice(0, 8) : [];
    // the directory's test sign-in stands for the local dev sign-in (as My Souls asks it); a provider token goes as it is
    const bearer = !auth ? `test:${tok.slice(4)}` : tok;
    const until = Date.now() + (cfg.v2CreateBudgetMs ?? 60_000), poll = cfg.v2CreatePollMs ?? 1000;
    const starting = () => [202, { ok: true, code: 'world.starting', starting: true, key, slug, retry_after: 2,
      message: 'Your world is still starting. It will appear on the world list when it is ready.' }];
    let r = null, d = {};
    for (;;) {
      r = await fetch(`${directoryUrl}/v1/worlds`, { method: 'POST', headers: { authorization: `Bearer ${bearer}`, 'content-type': 'application/json' },
        body: JSON.stringify({ key, name: slug, template, label: name, ...(isTimeZone(body?.timeZone) ? { time_zone: body.timeZone } : {}) }), signal: AbortSignal.timeout(Math.max(1000, Math.min(20_000, until - Date.now()))) }).catch(() => null);
      d = await r?.json().catch(() => ({})) ?? {};
      if (d.refused === 'create-key-reused' && others.length) { slug = others.shift(); continue; }
      if (!transientAnswer(r, d) || until - Date.now() <= poll) break;
      await pause(poll);
    }
    // #9694: the machine's host agent stayed down for the whole request: said by name, so the page can end with it
    if (d.refused === 'machine-unreachable')
      return [503, { ok: false, code: 'worlds.machine-unreachable', key, slug, retry_after: 5, message: 'The machine that makes new worlds does not answer. Ask again: the same world is asked for, never a second one.' }];
    if (transientAnswer(r, d))
      return [503, { ok: false, code: 'directory.unreachable', key, slug, retry_after: 5, message: 'The directory did not answer in time. Ask again: the same world is asked for, never a second one.' }];
    if (r.status === 503 && d.refused === 'world-starting') return starting();
    // #9694: a release pauses new worlds for some minutes; asked again with this key and address, the same world is made
    if (r.status === 503 && d.refused === 'worlds-paused')
      return [503, { ok: false, code: 'worlds.paused', key, slug, retry_after: 10, message: 'New worlds are paused for some minutes while the site is updated. Keep this window open: yours is made as soon as they are back.' }];
    if (r.status !== 200 || d.world?.name !== slug) {
      const status = r.status === 401 ? 401 : r.status === 429 ? 429 : r.status === 409 ? 409 : r.status === 503 ? 503 : 400;
      return [status, { ok: false, code: d.refused ?? `directory.${r.status}`, message: d.refused === 'world-limit-machine' && typeof d.limit === 'string' ? d.limit : `the new engine did not make the world: ${d.refused ?? r.status}${d.detail ? ` (${d.detail})` : ''}`, ...(d.retry_after ? { retry_after: d.retry_after } : {}) }];
    }
    // placement registers the route; the world is served and listed from the moment the routes file names it
    while (!cutover.routeOnly().includes(slug)) {
      if (Date.now() + poll > until) return starting();
      await pause(poll);
    }
    // the list's copy of the directory's rows, from an ask that starts after the row exists
    await directory.asking; directory.at = 0; await directoryWorlds();
    log(`created ${slug} (${template}) on the new engine, its creator ${d.world.creator}`);
    const made = routeOnlyWorld(slug);
    await lookGateways([made]);
    return [201, { ok: true, slug, url: auth ? `${wp(slug)}/?new=1` : `${wp(slug)}/?dev=1&new=1`, claimed: true, engine: 'new', world: describeRouteOnly(made) }];
  }
  /** `readBody` runs only once the owner is known (null: over the size limit). Every await is followed by a check that
   *  the world was not archived meanwhile, so nothing is written into a folder that has moved (the restore would refuse). */
  const TOO_BIG = [413, { ok: false, code: 'thumbnail.size', message: `a thumbnail is at most ${THUMB.maxBytes} bytes`, fix: 'Save it as a 1280×720 JPEG at quality 80 or lower (usually 100–250 KB).' }, { connection: 'close' }];
  const GONE = [404, { ok: false, code: 'not-found', message: 'this world was archived while the thumbnail was being checked' }];
  async function ownerThumbnail(w, method, readBody, authorization) {
    const gone = () => registry.get(w.slug) !== w || closing.has(w.slug);
    let a = await quietActorOf(w, authorization);
    if (gone()) return GONE;
    if (!a) return [401, { ok: false, code: 'unauthorized', message: "sign in, or use this world's god token", fix: "Run it from the world owner's agent folder (eden-god thumbnail), or send the owner's sign-in." }];
    // the site admin, by session only (the accounts the health page admits); the audit row tells it from the owner's own change
    if (!isOwner(w, a)) {
      if (a.via !== 'session' || !dash.owners().has(a.account)) return [403, { ok: false, code: 'forbidden', message: "only this world's owner or the site admin sets its thumbnail", fix: "Ask the world's owner; co-builders and visitors cannot change it." }];
      a = { ...a, via: 'site-admin' };
    }
    const wait = thumbRate(w.slug);
    if (wait !== null) return [429, rateRefusal(wait), { 'retry-after': String(wait) }];
    if (method === 'DELETE') {
      clearThumbnail(registry.worldDir(w.slug)); const rest = registry.update(w.slug, { thumbnail: undefined });   // undefined: dropped when the registry is written
      audit(dataDir, { op: 'thumbnail-clear', slug: w.slug, by: a.account, via: a.via });
      log(`${w.slug}: thumbnail cleared (${a.account})`);
      return [200, { ok: true, slug: w.slug, ...thumbView(rest) }];
    }
    const bytes = await readBody();
    if (bytes === null) { audit(dataDir, { op: 'thumbnail-refused', slug: w.slug, by: a.account, via: a.via, code: 'thumbnail.size', inputSha: null, sha: null }); return TOO_BIG; }   // not kept whole, so no sha
    const t = await intakeThumbnail(bytes, { words: [w.name], vetoed: (sha) => vetoed(sha, worldModeration(w), { fresh: true }) });
    if (gone()) return GONE;
    // every refusal of an image is on the record, with what was sent (inputSha) and, once validated, the stripped sha a veto names
    if (!t.ok) { audit(dataDir, { op: 'thumbnail-refused', slug: w.slug, by: a.account, via: a.via, code: t.body.code, inputSha: createHash('sha256').update(bytes).digest('hex'), sha: t.sha ?? null, ...(t.verdict ? { classifier: t.verdict.classifier, labels: t.verdict.labels } : {}) }); return [t.status, t.body]; }
    const dir = registry.worldDir(w.slug);
    writeThumbnail(dir, t.sha, t.bytes);   // the new file first, then the row, then the old file goes
    registry.update(w.slug, { thumbnail: { sha: t.sha, at: Date.now() } });
    pruneThumbnails(dir, t.sha);
    audit(dataDir, { op: 'thumbnail', slug: w.slug, by: a.account, via: a.via, sha: t.sha });
    log(`${w.slug}: thumbnail ${t.sha.slice(0, 12)} ${t.width}×${t.height} ${t.bytes.length} B (${a.account})`);
    return [200, { ok: true, slug: w.slug, ...thumbView(registry.get(w.slug)), sha: t.sha, width: t.width, height: t.height, bytes: t.bytes.length, stripped: t.stripped }];
  }

  // ---------- static (the web app itself; everything else comes from a world)
  // Lane W1: with the request, a static file also gets a validator (ETag/Last-Modified, 304 on a match) and, for models and
  // JSON (GLBs went uncompressed: the humanoid kit's rig is 530 KB), a brotli or gzip body made once per file version.
  const packed = new Map();
  function serveFile(res, file, cache, req) {
    let st; try { st = statSync(file); } catch { return false; }
    if (!st.isFile()) return false;
    const headers = { 'content-type': TYPES[extname(file).toLowerCase()] ?? 'application/octet-stream', 'cache-control': cache };
    if (!req) { res.writeHead(200, { ...headers, 'content-length': st.size }); createReadStream(file).pipe(res); return true; }
    const etag = `W/"${st.size.toString(36)}-${Math.floor(st.mtimeMs).toString(36)}"`;
    Object.assign(headers, { etag, 'last-modified': st.mtime.toUTCString() });
    if (req.headers['if-none-match'] === etag) { res.writeHead(304, headers).end(); return true; }
    const accept = String(req.headers['accept-encoding'] ?? '');
    // P1 phones: the web build's own .br/.gz (deploy/precompress.mjs, made at release time), when the browser takes them
    if (/\.(js|mjs|css|wasm|svg|json)$/i.test(file)) for (const [e, ext] of [['br', '.br'], ['gzip', '.gz']]) {
      if (!new RegExp(`\\b${e}\\b`).test(accept)) continue;
      let pst; try { pst = statSync(file + ext); } catch { continue; }
      if (!pst.isFile() || pst.mtimeMs < st.mtimeMs) continue;
      res.writeHead(200, { ...headers, 'content-encoding': e, vary: 'Accept-Encoding', 'content-length': pst.size });
      if (req.method === 'HEAD') res.end(); else createReadStream(file + ext).pipe(res);
      return true;
    }
    const enc = /\.(glb|json|bin)$/i.test(file) && st.size >= 1024 && st.size <= 32 << 20
      ? (/\bbr\b/.test(accept) ? 'br' : /\bgzip\b/.test(accept) ? 'gzip' : null) : null;
    if (!enc) { res.writeHead(200, { ...headers, 'content-length': st.size }); if (req.method === 'HEAD') res.end(); else createReadStream(file).pipe(res); return true; }
    const key = `${file}|${enc}`; let hit = packed.get(key);
    if (!hit || hit.etag !== etag) {
      const raw = readFileSync(file);
      hit = { etag, body: enc === 'br' ? brotliCompressSync(raw, { params: { [zlibConstants.BROTLI_PARAM_QUALITY]: 9, [zlibConstants.BROTLI_PARAM_SIZE_HINT]: raw.length } }) : gzipSync(raw, { level: 9 }) };
      packed.set(key, hit); if (packed.size > 256) packed.delete(packed.keys().next().value);
    }
    res.writeHead(200, { ...headers, 'content-encoding': enc, vary: 'Accept-Encoding', 'content-length': hit.body.length });
    res.end(req.method === 'HEAD' ? undefined : hit.body);
    return true;
  }
  const inside = (base, rel) => { const p = normalize(join(base, rel)); return p === base || p.startsWith(base + sep) ? p : null; };
  // 0.133.2 hotfix: the site-level Mars static files the old root world's server answered (apps/server/src/mars-static.ts):
  // /mars-assets/<file> from mars-web's top level (the static and campus manifests, the Draco decoders), and the published
  // /browser, /engine, /history, /2020, /models derivatives. With no old process left for a moved world they were a 404
  // here (the release's Mars web overlay fetches the manifests); now this release's mars-web answers them, same cache.
  const MARS_STATIC_CACHE = 'public, max-age=86400, stale-while-revalidate=604800';
  const marsRoot = marsWebDir ? resolve(marsWebDir) : null;
  const marsStatic = (path) => {
    if (!marsRoot || /[\\%]|\.\./.test(path)) return null;
    if (/^\/mars-assets\/[a-zA-Z0-9_./-]+\.(glb|json|webp|png|jpe?g|svg|bin|js|wasm)$/.test(path)) return inside(marsRoot, path.slice('/mars-assets'.length));
    return /^\/(browser|modular|engine|history|2020|models)\/[a-zA-Z0-9_./-]+\.(glb|json|webp|png|jpe?g|svg|bin)$/.test(path) || path === '/data/manifest.json' ? inside(marsRoot, path) : null;
  };
  const serveMarsStatic = (req, res, path) => { const f = marsStatic(path); return !!f && serveFile(res, f, MARS_STATIC_CACHE, req); };

  // ---------- proxy
  // P2: a refusal is held for a second before it is sent, so a flooder that waits for each answer (every HTTP client does)
  // sends at most one request a second per connection instead of thousands: the cheapest work for this shared loop is a
  // timer. At most 2,000 refusals are held at once; past that the connection is closed at once.
  let held = 0;
  function refuseSlowly(req, res, flooded) {
    if (held >= 2000) { res.shouldKeepAlive = false; json(res, flooded.status, flooded.body, { ...flooded.headers, connection: 'close' }); return; }
    held++; let done = false;
    const finish = () => { if (done) return; done = true; held--; clearTimeout(timer); };
    const timer = setTimeout(() => { finish(); if (!res.destroyed) json(res, flooded.status, flooded.body, flooded.headers); }, 1000);
    res.once('close', finish);
  }
  // the client hung up while we waited: nothing is sent on its behalf
  const clientGone = (req, res) => res.destroyed || req.socket.destroyed;
  /** #2304 A3: a world's page (the web build's, with the world's own title and links) and the build's files, served here
   *  for a world that is not up. False: not a page or a file of the build (the caller loads the world, or refuses). */
  function worldPage(req, res, slug, w, rest, filesOnly = false) {
    if (req.method !== 'GET' && req.method !== 'HEAD') return false;
    const head = { 'x-sim-cache': 'unloaded' };
    if (rest.startsWith('/assets/')) { const f = inside(webDir, rest); if (f && serveFile(res, f, 'public, max-age=31536000, immutable', req)) return true; return false; }
    if (rest === '/manifest.webmanifest') return serveFile(res, join(webDir, 'manifest.webmanifest'), 'public, max-age=3600', req);
    if (filesOnly || !(rest === '/' || rest === '/index.html' || soulPathId(rest) || pageAsk(req, rest))) return false;
    let html; try { html = readFileSync(join(webDir, 'index.html'), 'utf8'); } catch { return false; }
    sendPage(req, res, w, pageMeta(w, slug, rest), (meta) => withWorldMeta(html, meta), robotsOf(slug, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-cache', ...head }));
    return true;
  }
  /** #896: the published docs pages the build lists (docs/pages.json), for the sitemap; re-read when the build changes. */
  let docsList = { at: -1, pages: [] };
  function docsPages() {
    const f = join(webDir, 'docs', 'pages.json'); let m = -1; try { m = statSync(f).mtimeMs; } catch { return []; }
    if (m !== docsList.at) { try { docsList = { at: m, pages: JSON.parse(readFileSync(f, 'utf8')).pages.map((p) => p.url).filter((u) => /^\/docs(\/[a-z0-9-]+)*$/.test(u)) }; } catch { docsList = { at: m, pages: [] }; } }
    return docsList.pages;
  }
  /** #8160: the build's 32 px icon (assets/sim-icon-32-<hash>.png), for /favicon.ico; re-read when the assets change. */
  let iconFile = { at: -1, file: null };
  function favicon() {
    const d = join(webDir, 'assets'); let m = -1; try { m = statSync(d).mtimeMs; } catch { return null; }
    if (m !== iconFile.at) { let n = null; try { n = faviconAsset(readdirSync(d)); } catch { /* unreadable: none */ } iconFile = { at: m, file: n && join(d, n) }; }
    return iconFile.file;
  }
  /** #894: every response of an unlisted world says noindex, whatever the world sent (listing read per response, so
   *  listing or unlisting a world applies at once); a listed world's own headers pass unchanged. */
  const notServed = `No world is at this address. The worlds there are: ${publicOrigin}${B}/llms.txt, under Worlds.`;
  /** The worlds a crawler or an agent is told of: those the world list shows, also one with only a new-engine route
   *  (#10497). While the routes cannot be read, the registry's own. */
  const toldWorlds = () => { let routed = []; try { routed = routeOnlyWorlds(); } catch { /* the page of each says so itself */ } return publicWorlds([...registry.worlds, ...routed].filter((w) => !closing.has(w.slug))); };
  /** #897: the site's docs index (the build's llms.txt plus every listed world's reader, from the registry per request); null when the web app is not built. */
  async function siteIndex() { await listingKnown(); let idx; try { idx = readFileSync(join(webDir, 'llms.txt'), 'utf8'); } catch { return null; }
    return siteLlmsTxt(idx, { origin: publicOrigin, base: B, worlds: toldWorlds().map((w) => ({ ...w, description: templateDescription(w.template) })) }); }
  /** #6198: the chat-app connector (soul's src/mcp/server.mjs) answers the site's MCP card and every world's /mcp; the
   *  front door routes them to it (v2/tools/ops/proxy). One that reaches this server anyway is not found here, and never
   *  reaches a world. */
  function mcpNotHere(req, res) { json(res, 404, { code: 'mcp.not-here', message: 'This server does not answer MCP: the front door routes it to the chat-app connector.' }); }
  function robotsOf(slug, headers) { const w = slug ? registry.get(slug) : null; return w && isUnlisted(w) ? { ...headers, 'x-robots-tag': NOINDEX } : headers; }
  function proxyHttp(req, res, targetPort, { path, noindex = false, host = '127.0.0.1' } = {}) {
    if (clientGone(req, res)) return;
    const sent = performance.now();
    // Behind Caddy (a public origin other than our own) keep the visitor's x-forwarded-for, so per-person limits in
    // the worlds see people, not the proxy; locally it is set to the connecting address as before.
    const xff = behindProxy && req.headers['x-forwarded-for'] ? req.headers['x-forwarded-for'] : (req.socket.remoteAddress ?? '127.0.0.1');
    const up = request({ agent: WORLD_AGENT, hostname: host, port: targetPort, path: path ?? req.url, method: req.method, headers: { ...hopless(req.headers), 'x-forwarded-for': xff } }, (r) => {
      // hop-by-hop headers stay on their hop: an upstream `connection: keep-alive` would turn this server's own choice
      // back on (forward() closes after its response; Node lets a user connection header override that)
      const { connection: _c, 'keep-alive': _k, 'x-sim-account': _a, ...headers } = r.headers;
      // #1750 A2: the launcher's own wait (ceilings, a waking world) and the world's whole answer as seen from here, after the
      // world's own `world;dur` and `queue;dur`: upstream minus world is the hop and the world's event-loop wait before it read the request
      const now = performance.now(), mine = `launcher;dur=${((req.simT0 !== undefined ? sent - req.simT0 : 0)).toFixed(1)}, upstream;dur=${(now - sent).toFixed(1)}`;
      headers['server-timing'] = headers['server-timing'] ? `${headers['server-timing']}, ${mine}` : mine;
      res.writeHead(r.statusCode ?? 502, noindex ? { ...headers, 'x-robots-tag': NOINDEX } : headers);
      r.pipe(res);
    });
    up.on('error', (e) => { if (process.env.SIM_PROXY_DEBUG === '1' && !clientGone(req, res)) log(`proxy ${req.method} ${(path ?? req.url).split('?')[0]}: ${e.code ?? e.message} reused=${up.reusedSocket} headersSent=${res.headersSent}`); if (!res.headersSent) json(res, 502, { ok: false, code: 'world.unavailable' }); else res.destroy(); });
    req.on('aborted', () => up.destroy()); res.on('close', () => up.destroy());
    if (req.readableEnded) up.end(); else req.pipe(up);
  }
  /** #2393: a browser asking for one of a world's pages (not the Soul API, MCP, the launcher's routes or a file). */
  // #6360: the site's own "No page here", static: no script, nothing loaded from elsewhere, the path escaped
  const noPage = (req, res, path) => {
    const shown = path.replace(/[<>&"']/g, (c) => `&#${c.charCodeAt(0)};`);
    res.writeHead(404, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store', 'x-robots-tag': NOINDEX })
      .end(req.method === 'HEAD' ? undefined : `<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>No page here</title><body style="font:16px system-ui;max-width:640px;margin:12vh auto;padding:0 20px"><h1>No page here</h1><p>There is nothing at ${shown}.</p><p><a href="${B}/">See the worlds</a></p>`);
  };
  const pageAsk = (req, rest) => (req.method === 'GET' || req.method === 'HEAD') && !/^\/(?:v1|mcp|__)(?:\/|$)/.test(rest) && !extname(rest) && String(req.headers.accept ?? '').includes('text/html');
  /** A registry world no route sends to the new engine: nothing here runs it. */
  const oldEngine = (res, slug) => json(res, 503, { ok: false, code: 'world.old-engine', slug, message: `world ${slug} would run on the old engine, which this launcher does not start` }, { 'retry-after': '3' });
  async function toWorld(req, res, slug, url) {
    const w = registry.get(slug);
    if (cutover?.handle(req, res, w, url, { cold: oldCold(w), config: () => movedConfig(w) })) return;
    if (w && closing.has(slug)) { json(res, 503, { ok: false, code: 'world.closing', slug }, { 'retry-after': '5' }); return; }
    const v2 = w ? null : routeOnlyWorld(slug);
    if (v2) {
      // D2: a world with no old twin: its page and the web build's files here; its client, bodies and refused writes
      // answered by the fence above; anything else an old world would have answered is not here
      const rest = url.pathname.slice(wp(slug).length) || '/';
      if (routeOnlyPage(req, res, v2, rest) || worldPage(req, res, slug, v2, rest)) return;
      if (movedAsset(req, res, rest)) return;   // #9856: the library's models, as a moved world's page has them (soul.game's page asks its CDN for them)
      if (rest === '/v1/me' && req.method === 'GET') { await routeOnlyMe(res, req.headers.authorization); return; }
      if ((req.method === 'GET' || req.method === 'HEAD') && coldRead(res, v2, rest, url)) return;
      if (req.method === 'POST' && rest === '/v1/world/context/views') { await noPictures(req, res, slug, v2); return; }
      json(res, 404, { ok: false, code: 'world.new-engine', slug, message: 'This world runs on the new engine; this old route is not served for it.' }, { 'cache-control': 'no-store' }); return;
    }
    if (!w) {
      if ((req.headers.accept ?? '').includes('text/html')) { res.writeHead(404, { 'content-type': 'text/html; charset=utf-8' }).end(`<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>No such world</title><body style="font:16px system-ui;max-width:640px;margin:12vh auto;padding:0 20px"><h1>No world called “${slug.replace(/[<>&"]/g, '')}” here</h1><p><a href="${B}/">See the worlds here</a>, or make a new one.</p>`); return; }
      json(res, 404, { ok: false, code: 'world.not-served', slug, message: notServed }); return;
    }
    // #2540: uploads paused site-wide: a POST to one of the world's upload routes is answered here (reads and everything else pass)
    if (req.method === 'POST' && UPLOAD_ROUTE.test(url.pathname.slice(wp(slug).length)) && !registry.site().uploads) { res.shouldKeepAlive = false; json(res, 503, ...SITE_PAUSED.uploads); return; }
    // lane L1: the Soul API's ceilings (flood.mjs soulCeilings), answered at once without the world; a listen over its
    // listen ceiling is held up to listenHoldMs for a slot (the oldest listener on that key released first once it is
    // past its own deadline) and answered
    const edgeRest = url.pathname.slice(wp(slug).length) || '/', listen = edgeRest.startsWith('/v1/edge/') && requestClass(edgeRest, req.method) === 'listen';
    let gated = ceilings.check(req, slug, edgeRest, behindProxy, { deadlineMs: listen ? listenTimeoutMs(edgeRest, url.search) : 0, evict: () => res.destroy() });
    if (gated?.hold) { gated = await gated.hold(() => clientGone(req, res)); if (!gated) return; if (clientGone(req, res)) { gated.release?.(); return; } }
    if (gated?.refuse) { json(res, gated.refuse.status, gated.refuse.body, gated.refuse.headers); return; }
    if (gated) res.once('close', gated.release);
    // P2: one flooding visitor or agent is refused here (every world shares this loop)
    const flooded = flood(req, url.pathname.slice(wp(slug).length) || '/', behindProxy, slug);
    if (flooded) { refuseSlowly(req, res, flooded); return; }
    // 24 Nov: a world routed to the new engine: its page is the launcher's own (routeOnlyPage: the world's inline config
    // with its stream), with the build's files (#4561). Its other old reads are answered as a world's with no old twin
    // (its sign-in here, the rest 404 world.new-engine): the page draws the world from its stream.
    // D2b (0.134): every request of a moved world is answered here, a crawler's too: anything else is 404 world.new-engine
    // (Explore's place pictures among them: the page keeps those places as text).
    if (moved(w)) {
      if (routeOnlyPage(req, res, w, edgeRest) || worldPage(req, res, slug, w, edgeRest, true)) return;
      if (movedAsset(req, res, edgeRest) || shots.serve(req, res, slug, edgeRest)) return;
      if (edgeRest === '/v1/me' && req.method === 'GET') { await routeOnlyMe(res, req.headers.authorization); return; }
      if ((req.method === 'GET' || req.method === 'HEAD') && coldRead(res, w, edgeRest, url)) return;
      if (req.method === 'POST' && edgeRest === '/v1/world/context/views') { await noPictures(req, res, slug, w); return; }
      json(res, 404, { ok: false, code: 'world.new-engine', slug, message: 'This world runs on the new engine; this old route is not served for it.' }, { 'cache-control': 'no-store' }); return;
    }
    // an old world no route sends to the new engine: its page (a shared Soul's too, #8158) and the build's files, nothing else
    if (worldPage(req, res, slug, w, edgeRest)) return;
    if (crawlerAgent(req.headers['user-agent'])) { json(res, 503, { ok: false, code: 'world.unloaded', slug, message: 'This world is not loaded; its page is served without it.' }, { 'retry-after': '3600', 'cache-control': 'no-store' }); return; }
    oldEngine(res, slug);
  }
  /** lane srv-shed: the ceilings' refusals since this launcher started, by world then code (worlds with none left out).
   *  Public on /__sim/healthz (counts only, no Soul, account or address): sim-watch alerts on their growth. */
  function refusedByWorld() { const out = {}; for (const w of registry.worlds) { const r = ceilings.refused(w.slug); if (Object.keys(r).length) out[w.slug] = r; } return out; }
  /** Retired (a newer launcher serves now): anything still arriving here, on a connection opened before the switch,
   *  goes to the keeper's port, i.e. to the newer launcher; the connection closes after this response. */
  function forward(req, res) { res.shouldKeepAlive = false; proxyHttp(req, res, port, { path: req.url }); }

  const sockets = new Set();
  const server = createServer(async (req, res) => {
    req.simT0 = performance.now();   // #1750: arrival, for Server-Timing `launcher` (time here before the world was asked)
    const sock = req.socket; sock.simBusy = (sock.simBusy ?? 0) + 1; res.once('close', () => { sock.simBusy--; });
    if (closed) res.shouldKeepAlive = false;   // stopping: answered, then this connection ends (see close())
    if (retiredTo) { forward(req, res); return; }
    let url; try { url = new URL(req.url ?? '/', origin); } catch { json(res, 400, { ok: false, code: 'bad-url' }); return; }
    const canonical = canonicalRequest(url.pathname, B, registry);
    if (canonical && canonical !== url.pathname) {
      if ((req.method === 'GET' || req.method === 'HEAD') && (canonical === `${B}/` || canonical === `${B}/index.html` || /^.*\/w\/[a-z][a-z0-9-]*\/?$/.test(canonical))) {
        res.writeHead(308, { location: (canonical === `${B}/index.html` ? `${B}/` : canonical.replace(/\/?$/, '/')) + url.search }).end(); return;
      }
      url.pathname = canonical; req.url = url.pathname + url.search;
    }
    // while the next launcher is being prepared, creations and operator changes wait: they run here if it fails, there if not
    if (gate && req.method === 'POST' && (req.url ?? '').startsWith(`${B}/__sim/`)) { await gate.p; if (retiredTo) { forward(req, res); return; } }
    // Under --base everything of ours is <base>/…; `path` is the part after the base. Outside the base only the
    // public static files a world page also asks for at the root (/modular, /mars-assets, …) are answered, the way
    // the other release on the origin answers them in production; the rest is not ours.
    let path = url.pathname, outside = false;
    if (B) {
      if (path === B) { res.writeHead(308, { location: `${B}/${url.search}` }).end(); return; }
      if (path.startsWith(`${B}/`)) path = path.slice(B.length); else outside = true;
    }
    dash.noteWatch(req);   // lane DASH: sim-watch's last check (and what it saw down)
    try {
      // B3-2c: the site's public sign-in fields, in the shape the new system's pages read them (apps/web/src/pairing/signin.ts
      // SignInConfig, as v2/tools/origin/site.mjs answers): the pairing card (`/pair`, the directory's) then signs in with
      // this site's own provider session, the one the old page holds, and approves with it as a bearer. No secret here.
      if (path === '/v1/auth/config' && (req.method === 'GET' || req.method === 'HEAD')) {
        const p = auth?.public, host = String(req.headers.host ?? '');
        const loopback = /^(?:localhost|127\.(?:\d{1,3}\.){2}\d{1,3})(?::\d+)?$/.test(host) || host.startsWith('[::1]');
        if (!p || (p.clerkPublishableKey.startsWith('pk_test_') && !loopback)) json(res, 503, { code: 'auth-unconfigured', message: 'Sign-in is not configured. Ask the operator to configure the public provider.' });
        else json(res, 200, { authProvider: 'clerk', clerkPublishableKey: p.clerkPublishableKey, clerkIssuer: p.clerkIssuer,
          ...(p.clerkSatellite ? { clerkSatellite: { domain: p.clerkSatellite.domain, signInUrl: p.clerkSatellite.signInUrl } } : {}) }, { 'x-content-type-options': 'nosniff' });
        return;
      }
      if (path === '/__sim/op/cutover' && req.method === 'GET') {
        if (!direct(req)) { json(res, 403, { ok: false, code: 'operator-only' }); return; }
        try { json(res, 200, { ok: true, ...(cutover?.inspect(registry) ?? { configured: false }) }); }
        catch (e) { json(res, 503, { ok: false, code: e.message }); }
        return;
      }
      // #6340: the directory's world routes, exact paths only, when the front door has not sent them there itself
      if (DIRECTORY_WORLD_ROUTES.includes(path)) { await relayDirectoryWorld(req, res, path); return; }
      // #6198: a world's /mcp, moved or not, is the connector's (the front door's route), never a world's
      if (/^\/w\/[^/]+\/mcp(?:\/|$)/.test(path)) { mcpNotHere(req, res); return; }
      const cutoverSlug = /^\/(?:w|__sim\/worlds)\/([^/]+)(?:\/|$)/.exec(path)?.[1];
      const cutoverWorld = cutoverSlug && cutover ? registry.get(registry.resolveSlug(cutoverSlug)) ?? routeOnlyWorld(cutoverSlug) : null;
      // no table of the new engine's worlds was ever read here: which world this is cannot be told, so not "no such world"
      if (cutoverSlug && !cutoverWorld && cutover?.unread()) { json(res, 503, ...UNREAD); return; }
      // before the fence, which refuses a moved world's writes: its agents' revoke is the directory's, not the old world's
      const agentsRest = cutoverSlug ? path.replace(/^\/(?:w|__sim\/worlds)\/[^/]+/, '') : '';
      if (cutoverWorld && /^\/v1\/account\/agents(?:\/[^/]{1,128}\/revoke)?$/.test(agentsRest) && cutover.v2Stream(cutoverWorld)) { await movedAgents(req, res, agentsRest); return; }
      if (cutoverWorld && agentsRest === '/v1/account/session' && cutover.v2Stream(cutoverWorld)) { await movedSession(req, res); return; }
      // 26 Nov: and before it, a created world's owner lists or unlists it, in the directory (routeOnlyUnlisted)
      if (cutoverWorld?.routeOnly && path === `/__sim/worlds/${cutoverWorld.slug}/unlisted`) { await routeOnlyUnlisted(req, res, cutoverWorld); return; }
      // 26 Nov: and before it, a world with no old twin answers its agents as the front door routes a moved world's: the
      // bootstrap they pair from, and its gateway's paths at its own gatewayd (cutover.mjs `agent`). #6553: a bound
      // world's too, by its name in the new engine, so a write reaches its gateway before the fence refuses it.
      const agentish = /^\/(?:v2\/|v1\/bootstrap$|views\/world\.json$)/.test(agentsRest);   // only these can be (cutover.agent decides): a moved world's other requests skip the routes read
      const v2Slug = !cutoverWorld || !agentish ? null : cutoverWorld.routeOnly ? cutoverWorld.slug : cutover.v2World(cutoverWorld);
      const agent = v2Slug ? cutover.agent(v2Slug, agentsRest) : null;
      if (agent?.bootstrap) { if (req.method === 'GET' || req.method === 'HEAD') json(res, 200, agent.bootstrap, { 'x-content-type-options': 'nosniff' }); else json(res, 405, { refused: 'read-only' }); return; }
      if (agent) { if (agent.port) proxyHttp(req, res, agent.port, { path: agentsRest + url.search, noindex: true, host: agent.host }); else json(res, 503, { refused: 'world-routing-unconfigured' }); return; }
      if (cutoverWorld && cutover.handle(req, res, cutoverWorld, url, { cold: oldCold(cutoverWorld), config: () => movedConfig(cutoverWorld) })) return;
      if (url.pathname === '/ops' || path === '/ops' || url.pathname.startsWith('/ops/') || path.startsWith('/ops/')) {
        await overview.handle(req, res, url); return;
      }
      if (outside) {
        if (path === '/healthz' && direct(req)) { json(res, 200, { ok: true, service: 'world-launcher', base: B, build: BUILD }); return; }
        if ((req.method === 'GET' || req.method === 'HEAD') && serveMarsStatic(req, res, path)) return;
        json(res, 404, { ok: false, code: 'not-found', message: `this server answers under ${B}/` }); return;
      }
      // Independently proxyable primary sign-in route; never derives trusted settings from request headers.
      if (path === '/__sim/clerk-sign-in' && (req.method === 'GET' || req.method === 'HEAD')) {
        const page = primarySignInPage(auth?.public, url.search);
        if (!page) { json(res, 400, { ok: false, code: 'invalid-sign-in' }); return; }
        res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store', 'referrer-policy': 'no-referrer', 'x-robots-tag': 'noindex', 'x-frame-options': 'DENY', 'content-security-policy': page.csp }).end(req.method === 'HEAD' ? undefined : page.html); return;
      }
      if (path === '/__sim/client-errors') {
        // lane ERR: a page's error beacon (anyone; body-capped, per-address and site-wide limits) and the operator's summary
        if (req.method === 'POST') {
          const chunks = []; let n = 0;
          for await (const c of req) { n += c.length; if (n > 8192) { json(res, 413, { ok: false, code: 'too-large' }); return; } chunks.push(c); }
          const who = addressKey(req.headers['x-forwarded-for'] ?? req.socket.remoteAddress) ?? '';   // #2543
          const [st, out] = errors.ingest(who, req.headers['user-agent'], Buffer.concat(chunks));
          if (out) json(res, st, out); else res.writeHead(st, { 'cache-control': 'no-store' }).end(); return;
        }
        if (req.method === 'GET' && direct(req)) { json(res, 200, errors.summary({ limit: url.searchParams.get('limit'), world: url.searchParams.get('world') || undefined })); return; }
        json(res, 404, { ok: false, code: 'not-found' }); return;
      }
      if (path === '/v1/feed' && (req.method === 'GET' || req.method === 'HEAD')) { feed.serve(req, res, url); return; }   // #1876: public, no credentials
      if ((path === '/__sim/op/feed-post' || path === '/__sim/op/feed-stats') && req.method === 'POST') { await feed.op(req, res, path.slice('/__sim/op/'.length), direct(req)); return; }
      if (path === '/__sim/health' && (req.method === 'GET' || req.method === 'HEAD')) {
        // lane DASH: the page shell for anyone (no data in it); ?json=1 for the operator on loopback or a site owner's session
        if (!url.searchParams.has('json')) { res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store', 'x-robots-tag': 'noindex', 'referrer-policy': 'no-referrer' }).end(req.method === 'HEAD' ? undefined : dash.shell()); return; }
        const t0 = performance.now(), may = await dash.allowed(req, direct(req));
        if (may !== 200) { json(res, may, { ok: false, code: may === 401 ? 'sign-in' : may === 403 ? 'not-owner' : 'busy' }); return; }
        const d = await dash.json(); json(res, 200, d, { 'server-timing': `dash;dur=${(performance.now() - t0).toFixed(1)}` }); return;
      }
      // #2515 (E3): the public world list is the same for everyone; without a token the CDN may keep it briefly
      if (path === '/__sim/worlds.json' && req.method === 'GET') { const list = cutover?.unread() ? null : await worldsJson(); if (!list) json(res, 503, ...UNREAD); else json(res, 200, list, req.headers.authorization ? {} : EDGE_BRIEF); return; }
      // #4986: the web build's own files, for the mirror to the asset CDN: names and hashes of public, immutable files
      if (path === '/__sim/app-files.json' && req.method === 'GET') { const list = webFiles(); json(res, list ? 200 : 404, list ?? { ok: false, code: 'app-files.none', message: `This web build has no set of files that can be copied whole: ${webFiles.problem()}.` }); return; }
      if (path === '/__sim/my-souls.json' && req.method === 'GET') {
        const mine = await mySouls(req.headers.authorization);
        if (!mine) { json(res, 401, { ok: false, code: 'signin-required', message: 'sign in to see your Souls' }, { vary: 'authorization' }); return; }
        json(res, 200, { contract: 'my-souls/1', ...mine }, { vary: 'authorization' }); return;
      }
      const photoGet = (req.method === 'GET' || req.method === 'HEAD') && /^\/__sim\/soul-photo\/([a-z][a-z0-9-]{0,31})\/([A-Za-z0-9_-]{1,100})\/([a-f0-9]{64})\.png$/.exec(path);
      if (photoGet) {
        const w = registry.get(photoGet[1]);
        let bytes = null; try { bytes = w && !w.fork ? soulPhoto(join(registry.worldDir(w.slug), 'sim.db'), worldIdOf(w), photoGet[2], photoGet[3]) : null; } catch { /* unreadable: not found */ }
        if (!bytes) { json(res, 404, { ok: false, code: 'not-found' }); return; }
        res.writeHead(200, { 'content-type': 'image/png', 'x-content-type-options': 'nosniff', 'cache-control': 'public, max-age=31536000, immutable', 'content-length': bytes.length }).end(req.method === 'HEAD' ? undefined : bytes); return;
      }
      if (path === '/__sim/templates.json' && req.method === 'GET') { json(res, 200, { templates: offeredTemplates() }); return; }
      if (oldRoot && req.method === 'POST' && (path === '/__sim/worlds' || path === '/__sim/op/create-world')) {
        json(res, 403, { ok: false, code: 'creation.elsewhere', message: 'This server keeps the original worlds. Make new worlds at /worlds/.', url: '/worlds/' }); return;
      }
      if (path === '/__sim/worlds' && req.method === 'POST') {
        // #6403: with no directory to make it, a New world would be an old-engine world: refused, nothing made
        if (!v2CreateOn()) { json(res, 503, { ok: false, code: 'world.old-engine', message: 'New worlds are made by the directory, which this launcher is not bound to. Nothing was made.' }); return; }
        if (!registry.site().creation) { res.shouldKeepAlive = false; json(res, 503, ...SITE_PAUSED.creation); return; }   // #2540
        if (diskLow()) { json(res, 503, refusalBody('host.disk-low', 'The host\'s disk is nearly full, so new worlds are paused to keep the existing ones running. Nothing was made. Try again in 10 minutes.', 600_000, 'disk'), { 'retry-after': '600', 'cache-control': 'no-store' }); return; }   // #2538
        const chunks = []; let n = 0;
        for await (const c of req) { n += c.length; if (n > 16_384) { json(res, 413, { ok: false, code: 'too-large' }); return; } chunks.push(c); }
        let body; try { body = JSON.parse(Buffer.concat(chunks).toString('utf8') || '{}'); } catch { json(res, 400, { ok: false, code: 'bad-json' }); return; }
        // per-client creation limit (production): the first x-forwarded-for hop is the visitor Caddy saw
        const who = addressKey(req.headers['x-forwarded-for'] ?? req.socket.remoteAddress) ?? '';   // #2543: an IPv6 network by its /64
        const recent = (made.get(who) ?? []).filter((t) => Date.now() - t < 10 * 60_000);
        // W1: asking again for a world this launcher began (the key it gave back, within 10 minutes) is not another create
        for (const [k, v] of issued) if (Date.now() - v.at > 10 * 60_000) issued.delete(k);
        const again = (typeof body?.key === 'string' && body.key !== body.ask ? issued.get(body.key)?.slug === body.slug : typeof body?.ask === 'string' && issued.has(body.ask) && typeof body.name === 'string' && couldBe(body.name.trim(), issued.get(body.ask).slug));
        if (!again && recent.length >= createLimit) { json(res, 429, { ok: false, code: 'slow-down', message: `at most ${createLimit} new worlds per 10 minutes from one place` }, { 'retry-after': '120' }); return; }
        // counted from the ask, so creates still in flight count; given back (this one slot) when the answer is a plain
        // refusal or the create throws
        const slot = { at: Date.now() }; if (!again) made.set(who, [...recent, slot.at]);
        const giveBack = () => { const list = made.get(who) ?? [], i = list.indexOf(slot.at); if (i >= 0) list.splice(i, 1); };
        let out = null;
        try {
          // W1: on the new engine the directory makes creates one at a time itself, and placement may take minutes
          out = await createOnNewEngine(body, req.headers.authorization);
        } finally { if (!again && (!out || (out[0] >= 400 && !out[1].key))) giveBack(); }
        if (out[1].key) issued.set(out[1].key, { slug: out[1].slug, at: issued.get(out[1].key)?.at ?? Date.now() });
        else if (out[0] !== 201) { issued.delete(body?.key); issued.delete(body?.ask); }   // finally refused: nothing left to resume; a 201 may be lost on its way (#9899)
        if (out[0] === 201) worldsCreated++;
        json(res, out[0], out[1], out[1].retry_after ? { 'retry-after': String(out[1].retry_after) } : {}); return;
      }
      // #6403: forks of the old worlds are removed, and so is the operator's create, which made an old-engine world; their
      // routes stay only to say so
      const goneOp = path.match(/^\/__sim\/op\/(create-world|register-fork|remove-fork)$/)?.[1];
      if (goneOp && req.method === 'POST') {
        if (!direct(req)) { json(res, 403, { ok: false, code: 'local-only', message: 'operator commands are accepted only from this machine' }); return; }
        json(res, 410, { ok: false, code: 'world.old-engine', message: goneOp === 'create-world' ? 'This command made worlds for the old engine, which is gone; New world on the site makes one on the new engine. Nothing was made.' : 'Forks of the old worlds are removed; nothing was registered or removed.' }); return;
      }
      const siteOp = path.match(/^\/__sim\/op\/(set-claimable|set-unlisted|set-heap|set-read-workers|set-limits|set-site|resume-world|archive-world|restore-world|list-archive|audit)$/)?.[1];
      if (siteOp && req.method === 'POST') {
        if (!direct(req)) { json(res, 403, { ok: false, code: 'local-only', message: 'operator commands are accepted only from this machine' }); return; }
        const chunks = []; for await (const c of req) chunks.push(c);
        let body; try { body = JSON.parse(Buffer.concat(chunks).toString('utf8') || '{}'); } catch { json(res, 400, { ok: false, code: 'bad-json' }); return; }
        const out = await ({ 'set-claimable': opSetClaimable, 'set-unlisted': opSetUnlisted,
          // lane L1: one world's Soul API ceilings (flood.mjs SOUL_CEILINGS names; positive numbers; null drops one), at once
          'set-limits': (b) => { const w = registry.get(typeof b?.slug === 'string' ? b.slug : ''); if (!w) return [404, { ok: false, code: 'not-found', message: 'no world by that slug' }]; const ch = b?.limits; const names = Object.keys(ceilings.limits(w.slug)); if (!ch || typeof ch !== 'object' || Object.entries(ch).some(([k, v]) => !names.includes(k) || (v !== null && !(Number.isFinite(v) && v > 0)))) return [400, { ok: false, code: 'bad-limits', message: `limits: {${names.join(', ')}}: positive numbers, or null for the default` }]; const next = { ...(w.limits ?? {}) }; for (const [k, v] of Object.entries(ch)) if (v === null) delete next[k]; else next[k] = v; registry.update(w.slug, { limits: Object.keys(next).length ? next : undefined }); log(`limits ${w.slug} ${JSON.stringify(next)} (operator)`); return [200, { ok: true, slug: w.slug, limits: ceilings.limits(w.slug) }]; },
          // lane L1: one world's heap cap (MB, 256-8192; null = the launcher's default); applies from its next boot
          'set-heap': (b) => { const w = registry.get(typeof b?.slug === 'string' ? b.slug : ''); if (!w) return [404, { ok: false, code: 'not-found', message: 'no world by that slug' }]; const mb = b?.worldHeapMb; if (mb !== null && !(Number.isInteger(mb) && mb >= 256 && mb <= 8192)) return [400, { ok: false, code: 'bad-heap', message: 'worldHeapMb: an integer 256-8192, or null for the default' }]; registry.update(w.slug, { worldHeapMb: mb ?? undefined }); log(`heap ${w.slug} ${mb ?? 'default'} MB (operator; from its next boot)`); return [200, { ok: true, slug: w.slug, heapMb: worldHeapMb(registry.get(w.slug), prod.worldHeapMb) }]; },
          'set-read-workers': (b) => { const w = registry.get(typeof b?.slug === 'string' ? b.slug : ''); if (!w) return [404, { ok: false, code: 'not-found', message: 'no world by that slug' }]; const n = b?.readWorkers; if (n !== null && !(Number.isInteger(n) && n >= 0 && n <= 4)) return [400, { ok: false, code: 'bad-read-workers', message: 'readWorkers: an integer 0-4, or null for the default' }]; registry.update(w.slug, { readWorkers: n ?? undefined }); log(`read workers ${w.slug} ${n ?? 'default'} (operator; from its next boot)`); return [200, { ok: true, slug: w.slug, readWorkers: readWorkersOf(registry.get(w.slug)) }]; },
          // lane L1: ended a world's hold; no world has a process here to hold
          'resume-world': (b) => { const w = registry.get(typeof b?.slug === 'string' ? b.slug : ''); if (!w) return [404, { ok: false, code: 'not-found', message: 'no world by that slug' }]; return [409, { ok: false, code: 'not-held', message: `${w.slug} is not held` }]; },
          'archive-world': (b) => { const w = registry.get(typeof b?.slug === 'string' ? b.slug : ''); return w ? archive(w, 'operator', b?.reason) : [404, { ok: false, code: 'not-found', message: 'no world by that slug' }]; },
          'restore-world': (b) => { const r = restoreWorld({ registry, dataDir }, b?.id, 'operator'); if (r[0] === 200) log(`restored ${r[1].slug} from ${r[1].id} (operator)`); return r; },
          'list-archive': () => [200, { ok: true, archive: listArchive(dataDir) }],
          // #2540: the site switches (uploads, creation: true on, false paused), at once, kept in worlds.json, audited
          'set-site': (b) => { const ch = Object.fromEntries(['uploads', 'creation'].filter((k) => b?.[k] !== undefined).map((k) => [k, b[k]])); if (!Object.keys(ch).length || Object.values(ch).some((v) => typeof v !== 'boolean')) return [400, { ok: false, code: 'bad-site', message: 'uploads, creation: true (on) or false (off)' }]; const before = registry.site(), site = registry.setSite(ch); audit(dataDir, { op: 'set-site', by: 'operator', before, site }); log(`site ${JSON.stringify(site)} (operator)`); return [200, { ok: true, site }]; },
          'audit': (b) => [200, { ok: true, audit: readAudit(dataDir, typeof b?.slug === 'string' ? b.slug : undefined) }] })[siteOp](body); json(res, out[0], out[1]); return;
      }
      // lane OPS2: the operator's TEST-Soul commands and the test-world flag (op-souls.mjs), direct loopback only
      const soulOp = path.match(/^\/__sim\/op\/(?:soul-(pending|approve|message|inbox|delete)|(set-test)|(god-pending|god-approve))$/);
      if (soulOp && req.method === 'POST') {
        if (!direct(req)) { json(res, 403, { ok: false, code: 'local-only', message: 'operator commands are accepted only from this machine' }); return; }
        const chunks = []; let n = 0;
        for await (const c of req) { n += c.length; if (n > 16_384) { json(res, 413, { ok: false, code: 'too-large' }); return; } chunks.push(c); }
        let body; try { body = JSON.parse(Buffer.concat(chunks).toString('utf8') || '{}'); } catch { json(res, 400, { ok: false, code: 'bad-json' }); return; }
        const out = soulOp[2] ? opSetTest({ body, registry, dataDir, log }) : await opSoul({ verb: soulOp[1] ?? soulOp[3], body, registry, dataDir, log,
          ensure: (w) => Promise.reject(new Error(`world ${w.slug} would run on the old engine, which this launcher does not start`)) });
        json(res, out[0], out[1]); return;
      }
      const own = path.match(/^\/__sim\/worlds\/([a-z][a-z0-9-]{0,31})\/(archive|unlisted|offer|offer\/accept|offers\/cancel|transfer|cobuilders|cobuilders\/(?:invite|remove)|cobuild\/pair\/(?:start|poll|approve))$/);
      if (own && (req.method === 'POST' || req.method === 'GET')) {
        const w = registry.get(own[1]); if (!w || closing.has(w.slug)) { json(res, 404, { ok: false, code: 'not-found' }); return; }
        let body = Object.fromEntries(url.searchParams);
        if (req.method === 'POST') {
          const chunks = []; let n = 0;
          for await (const c of req) { n += c.length; if (n > 16_384) { json(res, 413, { ok: false, code: 'too-large' }); return; } chunks.push(c); }
          try { body = JSON.parse(Buffer.concat(chunks).toString('utf8') || '{}'); } catch { json(res, 400, { ok: false, code: 'bad-json' }); return; }
        }
        const out = own[2] === 'archive' || own[2] === 'unlisted' ? (req.method === 'POST' ? await (own[2] === 'archive' ? ownerArchive : ownerSetUnlisted)(w, body, req.headers.authorization) : null) : await handoff(w, own[2], req.method, body, req.headers.authorization);
        if (!out) { json(res, 405, { ok: false, code: 'method' }); return; }
        json(res, out[0], out[1]); return;
      }
      const thumbOwn = path.match(/^\/__sim\/worlds\/([a-z][a-z0-9-]{0,31})\/thumbnail$/);
      if (thumbOwn) {
        if (req.method !== 'POST' && req.method !== 'DELETE') { json(res, 405, { ok: false, code: 'method', message: 'POST a JPEG, or DELETE' }, { allow: 'POST, DELETE' }); return; }
        if (req.method === 'POST' && !registry.site().uploads) { res.shouldKeepAlive = false; json(res, 503, ...SITE_PAUSED.uploads); return; }   // #2540
        const w = registry.get(registry.resolveSlug(thumbOwn[1]) ?? ''); if (!w || closing.has(w.slug)) { json(res, 404, { ok: false, code: 'not-found' }); return; }
        if (Number(req.headers['content-length']) > THUMB.maxBytes) { res.shouldKeepAlive = false; json(res, ...TOO_BIG); return; }
        // the body is read only after the owner is known: nobody else makes the launcher hold half a megabyte
        const readBody = async () => { const chunks = []; let n = 0; for await (const c of req) { n += c.length; if (n > THUMB.maxBytes) return null; chunks.push(c); } return Buffer.concat(chunks, n); };
        const out = await ownerThumbnail(w, req.method, readBody, req.headers.authorization);
        if (out[2]?.connection === 'close' || (req.method === 'POST' && !req.readableEnded)) res.shouldKeepAlive = false;   // an unread body never shares the socket
        json(res, out[0], out[1], out[2] ?? {}); return;
      }
      const thumbGet = (req.method === 'GET' || req.method === 'HEAD') && path.match(THUMB_PATH);
      if (thumbGet) {
        const w = thumbGet[1] === '_template' ? null : registry.get(thumbGet[1]);
        const file = vetoed(thumbGet[2], worldModeration(w)) ? null : thumbGet[1] === '_template' ? defaultThumbs.file(thumbGet[2]) : w && w.thumbnail?.sha === thumbGet[2] ? thumbnailFile(registry.worldDir(w.slug), thumbGet[2]) : covers.file(thumbGet[1], thumbGet[2]);   // a vetoed picture is gone; else the launcher's drawing of the world (world-covers.mjs)
        if (!file) { json(res, 404, { ok: false, code: 'not-found' }); return; }
        res.setHeader('x-content-type-options', 'nosniff');
        if (serveFile(res, file, THUMB_CACHE, req)) return;
        json(res, 404, { ok: false, code: 'not-found' }); return;
      }
      if (path.startsWith('/__sim/site/')) { json(res, 404, { ok: false, code: 'not-found' }); return; }   // the old worlds' travel relay
      const one = path.match(/^\/__sim\/worlds\/([a-z][a-z0-9-]{0,31})(\/previews)?$/);
      if (one && req.method === 'GET') {
        const w = registry.get(one[1]);
        // W1: a world with no old twin (D2) is described as the list describes it; nothing of an old world was seen
        const v2 = w || one[2] ? null : routeOnlyWorld(one[1]);
        if (v2) { await lookGateways([v2]); json(res, 200, { world: describeRouteOnly(v2), seen: { looks: 0, lastLookAt: null, agentSeenAt: null, previews: 0 } }); return; }
        if (!w) { json(res, 404, { ok: false, code: 'not-found' }); return; }
        await lookGateways([w]);
        const s = seenOf(w.slug);
        if (one[2]) {
          // the god's unpublished plans in an old world: its own process told who may see them
          json(res, 401, { ok: false, code: 'unauthorized', message: 'a god token for this world is required' }); return;
        }
        json(res, 200, { world: describe(w), seen: { looks: s.looks, lastLookAt: s.lastLookAt, agentSeenAt: s.agentSeenAt, previews: s.previews.length } }); return;
      }
      if (path === '/__sim/launcher' && req.method === 'GET') {
        if (!direct(req)) { json(res, 404, { ok: false, code: 'not-found' }); return; }
        json(res, 200, { origin, publicOrigin: prod.publicOrigin, devAuth: prod.devAuth, dataDir, range, maxWorlds: MAX_WORLDS, maxRunning: prod.maxRunning, minFreeMb: prod.minFreeMb, memAvailableMb: memAvailableMb(), placeShots: shotKeeper?.status() ?? null, covers: coverKeep?.status() ?? null, children: registry.worlds.map((w) => ({ slug: w.slug, viewers: 0, heapMb: w.fork ? (w.worldHeapMb ?? cfg.forkHeapMb ?? 1536) : worldHeapMb(w, prod.worldHeapMb), ...NO_PROCESS })), worldsMemMb: prod.worldsMemMb }); return;
      }
      // lane L7: Prometheus text for the worlds and the launcher (LOAD-CONTRACT §5), loopback only
      if (path === '/__sim/metrics' && req.method === 'GET') { if (!direct(req)) { json(res, 404, { ok: false, code: 'not-found' }); return; } serveMetrics(res, { launcher: { build: BUILD, maxRunning: prod.maxRunning, maxWorlds: MAX_WORLDS, memAvailableMb: memAvailableMb(), ...launcherGauges() }, clientErrors: errors, worlds: registry.worlds.map((w) => ({ slug: w.slug, status: NO_PROCESS.status, viewers: 0, refused: ceilings.refused(w.slug), listenHeld: ceilings.held(w.slug), live: readLive(registry.worldDir(w.slug)) })) }); return; }
      // #1150: every world's recoveries and halts from its own store, asleep or not; ?world= adds that world's records. Loopback only.
      if (path === '/__sim/glitches' && req.method === 'GET') {
        if (!direct(req)) { json(res, 404, { ok: false, code: 'not-found' }); return; }
        const one = url.searchParams.get('world'), limit = Math.min(1000, Math.max(0, Number(url.searchParams.get('limit')) || 50)), worlds = {};
        for (const w of registry.worlds) { if (one && w.slug !== one) continue; const g = readGlitches(join(registry.worldDir(w.slug), 'sim.db'), { limit: one ? limit : 0 }); if (g?.total) worlds[w.slug] = g; }
        json(res, 200, { ok: true, worlds }); return;
      }
      if (path === '/__sim/usage' && req.method === 'GET') { json(res, ...(direct(req) ? usage.report(url.searchParams.get('days') ?? undefined, registry.worlds.filter((w) => w.test === true).map((w) => w.slug)) : [404, { ok: false, code: 'not-found' }])); return; }   // #1942, loopback only
      // #2513: the address this request is keyed on: the first X-Forwarded-For entry behind the proxy (as the flood guard
      // and the ceilings take it), else the TCP peer. Public, since it is the caller's own address; never a header
      // verbatim: anything that is not an address answers null. deploy/caddy/check-soul-game.mjs compares it from outside.
      if (path === '/__sim/whoami' && (req.method === 'GET' || req.method === 'HEAD')) {
        const a = (behindProxy ? forwardedAddress(req.headers['x-forwarded-for']) : null) || (req.socket.remoteAddress ?? '');   // #2543
        json(res, 200, { address: isIP(a) ? a : null }); return;
      }
      if ((path === '/__sim/healthz' || path === '/healthz') && (req.method === 'GET' || req.method === 'HEAD')) {
        const host = hostHealth(dataDir); // deploy/host-health.mjs (timer): `hostOk` (+ short `hostCodes` when not ok) public, the numbers loopback-only
        const wcodes = [...new Set([...readAlertProblems(dataDir).map((x) => x.code), ...(diskLow() ? ['disk'] : []), ...(cutover?.kept?.() ? ['binding-kept'] : []) /* #9991 */])];   // #2541: firing telemetry alerts too; #2538: the launcher's own disk floor raises `disk` now
        // the alerts file read now supersedes the timer's copy of it, so a resolved alert clears at once
        const hc = host && !host.ok ? (host.codes ?? []).filter((c) => !c.startsWith('alert:')) : [];
        const hostOk = (host ? host.ok || (host.codes?.length > 0 && !hc.length) : true) && !wcodes.length, hostCodes = [...new Set([...hc, ...wcodes])];
        json(res, 200, { ok: true, service: 'world-launcher', build: BUILD, auth: auth ? 'clerk' : 'dev', worlds: registry.worlds.length, running: 0, maxWorlds: MAX_WORLDS, maxRunning: prod.maxRunning, site: registry.site() /* #2540 */,...(host || wcodes.length ? { hostOk, ...(hostOk ? {} : { hostCodes }) } : {}), clientErrorsNew: errors.newSinceRelease(), clientErrorsRate10m: errors.rate10m(), refused: refusedByWorld(), ...(direct(req) ? { memAvailableMb: memAvailableMb(), ...(host ? { host } : {}) } : {}) }); return;
      }
      const to = redirects?.target(req, path, url);
      if (to) { res.writeHead(302, { location: to, 'cache-control': 'no-store' }).end(); return; }
      const world = path.match(/^\/w\/([^/]+)(?:\/|$)/)?.[1];
      if (world) {
        if (!SLUG_RE.test(world)) { json(res, 404, { ok: false, code: 'world.not-served', message: notServed }); return; }
        if (path === `/w/${world}`) { res.writeHead(308, { location: `${wp(world)}/${url.search}` }).end(); return; }
        // #897: an unlisted world has no public reader (its page and skills still answer at their URLs)
        let plain = path; try { plain = decodeURIComponent(path); } catch { /* malformed: compared as sent */ }
        // #8156: a world's llms.txt is a short page about the world from the facts the world list gives (worldLlmsTxt),
        // answered here for any world the launcher knows; it links the pairing script (instructions.md), never is it
        if (plain === `/w/${world}/llms.txt` && (req.method === 'GET' || req.method === 'HEAD')) {
          const w = await worldAt(world);
          if (w && isUnlisted(w)) { json(res, 404, { ok: false, code: 'world.unlisted' }); return; }
          if (w) {
            if (oldCold(w)) await directoryWorlds();   // its Soul count is the directory's (at most every 10 s)
            const row = w.routeOnly ? describeRouteOnly(w) : describe(w), things = req.method === 'HEAD' ? [] : await thingsAbout(req, w);
            res.writeHead(200, { 'content-type': 'text/markdown; charset=utf-8', 'cache-control': 'no-cache' })
              .end(req.method === 'HEAD' ? undefined : worldLlmsTxt({ ...row, description: templateDescription(row.template) }, { origin: publicOrigin, base: B, things }));
            return;
          }
        }
        if (await worldThingsRoute(req, res, world, plain.slice(`/w/${world}`.length))) return;   // #10216
        // a world's site routes answer the relay above, never the public proxy
        if (path.startsWith(`/w/${world}/v1/site/`)) { json(res, 404, { ok: false, code: 'not-found' }); return; }
        await toWorld(req, res, world, url); return;
      }
      if (req.method === 'GET' || req.method === 'HEAD') {
        // The retired list ignored hashes. An explicit empty fragment prevents browsers inheriting a hash that
        // would select single-world mode at the root; queries remain intact. No legacy HTML is sent.
        if (path === '/old' || path === '/old/') { res.writeHead(308, { location: `${B}/${url.search}#`, 'cache-control': 'no-store' }).end(); return; }
        // #8160: the addresses people and tools try first (crawl.mjs): terms and privacy, the tab icon, security.txt
        if (Object.hasOwn(SITE_REDIRECTS, path)) { res.writeHead(302, { location: `${B}${SITE_REDIRECTS[path]}`, 'cache-control': 'public, max-age=3600' }).end(); return; }
        if (path === '/favicon.ico') { const f = favicon(); if (f && serveFile(res, f, 'public, max-age=86400', req)) return; json(res, 404, { ok: false, code: 'not-found' }); return; }
        if (path === '/.well-known/security.txt') { res.writeHead(200, { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'public, max-age=86400' }).end(req.method === 'HEAD' ? undefined : securityTxt({ origin: publicOrigin, base: B, now: Date.now() })); return; }
        // #894: what crawlers are told (crawl.mjs); answered here, no world is woken. The sitemap is read from the registry
        // per request, so a world listed or unlisted appears or drops out at once.
        if (path === '/robots.txt') { res.writeHead(200, { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'public, max-age=3600' }).end(req.method === 'HEAD' ? undefined : robotsTxt({ origin: publicOrigin, base: B })); return; }
        if (path === '/sitemap.xml') { await listingKnown(); res.writeHead(200, { 'content-type': 'application/xml; charset=utf-8', 'cache-control': 'no-cache' }).end(req.method === 'HEAD' ? undefined : sitemapXml({ origin: publicOrigin, base: B, pages: docsPages(), worlds: toldWorlds() })); return; }
        // The home page is an app: a reader that prefers Markdown (wantsMarkdown) gets the docs index, the same text as /llms.txt;
        // either answer names it in a Link header, for a reader that got the page.
        if (path === '/') { res.setHeader('vary', 'Accept'); res.setHeader('link', `<${publicOrigin}${B}/llms.txt>; rel="alternate"; type="text/markdown"`); const idx = wantsMarkdown(req.headers.accept) ? await siteIndex() : null;
          if (idx !== null) { res.writeHead(200, { 'content-type': 'text/markdown; charset=utf-8', 'cache-control': 'no-cache' }).end(req.method === 'HEAD' ? undefined : idx); return; } }
        if (path === '/' || path === '/index.html') { if (serveFile(res, join(webDir, 'index.html'), 'no-cache')) return; res.writeHead(500, { 'content-type': 'text/plain' }).end('The web app is not built: pnpm --filter @souls/web build'); return; }
        // #896: the docs, llms.txt and the changelog's Markdown twin, all built into the web build (apps/web/src/docs-site.ts).
        // A page answers as HTML, or as its Markdown twin at <path>.md or for `Accept: text/markdown`.
        if (path === '/llms-full.txt' && serveFile(res, join(webDir, 'llms-full.txt'), 'no-cache', req)) return;
        // #897: the root llms.txt is the build's docs index plus every listed world's reader (registry, per request)
        if (path === '/llms.txt') { const idx = await siteIndex();
          if (idx !== null) { res.writeHead(200, { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'no-cache' }).end(req.method === 'HEAD' ? undefined : idx); return; } }
        if (path === '/.well-known/mcp/server.json') { mcpNotHere(req, res); return; }
        const doc = docFile(path, req.headers.accept), negotiated = /^\/docs(?:\.md$|\/|$)|^\/changelog(?:\/|\.md|\/\d{4}-\d{2}(?:\.md)?)?$/.test(path);
        if (negotiated) res.setHeader('vary', 'Accept');
        if (doc && serveFile(res, join(webDir, doc), 'no-cache', req)) return;
        // #388/#584: build-time changelog HTML, no script/API collection; reviewed optional journal media can load separately.
        if ((path === '/changelog' || path === '/changelog/') && serveFile(res, join(webDir, 'changelog.html'), 'no-cache', req)) return;
        // #896: the site's own paths end here: a miss is a plain 404, never handed to a world (which could wake it)
        if (negotiated || path === '/llms.txt' || path === '/llms-full.txt') { res.removeHeader('vary'); json(res, 404, { ok: false, code: 'docs.not-found' }); return; }
        // lane P4: the installable-app manifest beside the world list (apps/web/src/pwa-manifest.ts)
        if (path === '/manifest.webmanifest' && serveFile(res, join(webDir, 'manifest.webmanifest'), 'public, max-age=3600', req)) return;
        if (path.startsWith('/assets/')) { const f = inside(webDir, path); if (f && serveFile(res, f, 'public, max-age=31536000, immutable', req)) return; }  // P1: req = ETag/304 + precompressed .br/.gz
        // this release's /modular (the humanoid kit and the environment GLBs; release.sh links the commit's own copy into
        // mars-web): served here, so composed bodies and characters never depend on which world happens to be awake. An
        // old-world fork has no humanoid kit, and its descriptor's mars-web is the copy sealed at cutover (legacy: the
        // 3.19 character wire files *.mesh.glb + clips-*.glb were a 404 there and /w/eden never drew). A file this release
        // lacks still goes to a world below.
        if (path.startsWith('/modular/') && marsWebDir && !/[\\%]|\.\./.test(path) && /\.(glb|json|bin|webp|png|jpe?g|svg)$/i.test(path)) { const f = inside(join(marsWebDir, 'modular'), path.slice('/modular'.length)); if (f && serveFile(res, f, 'public, max-age=86400, stale-while-revalidate=604800', req)) return; }
        if (path.startsWith('/world-assets/')) {
          // #6382: a malformed percent-escape is the client's bad address, not a server error
          let rel; try { rel = decodeURIComponent(path.slice('/world-assets'.length)); } catch { json(res, 400, { ok: false, code: 'bad-path' }); return; }
          const f = inside(join(root, 'worlds'), rel); if (f && serveFile(res, f, 'public, max-age=3600', req)) return;
        }
        if (serveMarsStatic(req, res, path)) return;
      }
      // #6360: a page ask that no rule above claimed is "No page here", but the stream's paths (/s/) and, at a legacy
      // root, a path an original world owned
      if (pageAsk(req, path) && !/^\/s(?:\/|$)/.test(path) && !(oldRoot && legacyWorldFor(path))) { noPage(req, res, path); return; }
      json(res, 404, { ok: false, code: 'not-found' });
    } catch (e) {
      // #6382: the exception goes to the log only; the caller gets a fixed message and an id to quote
      const id = randomBytes(6).toString('hex');
      log(`error ${id} ${req.method} ${path}: ${e.stack ?? e.message}`);
      if (!res.headersSent) json(res, 500, { ok: false, code: 'internal', message: 'Something went wrong on our side.', requestId: id }); else res.destroy();
    }
  });
  // Idle keep-alive connections outlive the proxy's own idle timeout (Caddy's upstream default is 2 min), so the proxy, not
  // this server, closes them: a server-side close races a request the proxy is sending on that connection, and a POST
  // lost that way is a 502 page (Node's 5 s default did this between releases too). headersTimeout stays above it.
  server.requestTimeout = 0; server.timeout = 0; server.keepAliveTimeout = KEEP_ALIVE_MS; server.headersTimeout = KEEP_ALIVE_MS + 5_000;
  server.on('connection', (s) => { sockets.add(s); s.on('close', () => sockets.delete(s)); });
  /** Pipe an upgrade to a port; `refused` (optional) runs instead when nothing answers there before the pipe starts. */
  function pipeUpgrade(req, socket, head, p, refused, host = '127.0.0.1') {
    let piped = false;
    const up = connect(p, host, () => {
      piped = true;
      up.write(`${req.method} ${req.url} HTTP/${req.httpVersion}\r\n${Object.entries(req.headers).flatMap(([k, v]) => Array.isArray(v) ? v.map((x) => `${k}: ${x}`) : [`${k}: ${v}`]).join('\r\n')}\r\n\r\n`);
      if (head.length) up.write(head);
      socket.pipe(up).pipe(socket);
    });
    up.on('error', () => { if (!piped && refused) { up.destroy(); refused(); } else socket.destroy(); });
    socket.on('error', () => up.destroy()); socket.on('close', () => up.destroy()); up.on('close', () => { if (piped || !refused) socket.destroy(); });
  }
  server.on('upgrade', async (req, socket, head) => {
    socket.simUpgraded = true;
    if (retiredTo) { pipeUpgrade(req, socket, head, port); return; }
    const raw = req.url ?? '', q = raw.indexOf('?'), pathname = q < 0 ? raw : raw.slice(0, q);
    const canonical = canonicalRequest(pathname, B, registry);
    if (canonical) req.url = canonical + (q < 0 ? '' : raw.slice(q));
    const u = req.url ?? '', rel = !B ? u : u.startsWith(`${B}/`) ? u.slice(B.length) : '';
    const slug = rel.match(/^\/w\/([a-z][a-z0-9-]{0,31})(?:[/?]|$)/)?.[1];
    const w = slug && !closing.has(slug) && registry.get(slug);
    // 26 Nov: a world with no old twin: its agents' socket goes to its own gatewayd (cutover.mjs `agent`), at /v2/ws;
    // #6553: a bound world's too, by its name in the new engine, before its old socket path
    const ws = /^\/w\/([a-z0-9][a-z0-9-]{0,62})\/v2\/ws(\?free=1)?$/.exec(rel);
    const v2Slug = !ws ? null : w ? cutover?.v2World(w) : routeOnlyWorld(ws[1]) ? ws[1] : null;
    const agent = v2Slug ? cutover?.agent(v2Slug, '/v2/ws') : null;
    if (agent?.port) { req.url = `/v2/ws${ws[2] ?? ''}`; pipeUpgrade(req, socket, head, agent.port, undefined, agent.host); return; }
    if (agent && w) { socket.end('HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n'); return; }
    if (!w && ws && cutover?.unread()) { socket.end('HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n'); return; }
    if (!w) { socket.end('HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n'); return; }
    // lane L1: WebSockets count toward the address's concurrent ceiling
    const slot = ceilings.socket(slug, behindProxy ? addressKey(req.headers['x-forwarded-for']) : null);   // #2543
    if (!slot) { socket.end('HTTP/1.1 429 Too Many Requests\r\nRetry-After: 5\r\nConnection: close\r\n\r\n'); return; }
    socket.once('close', slot.release);
    // an old world no route sends to the new engine: nothing here runs it (a crawler is told to come back much later)
    socket.end(`HTTP/1.1 503 Service Unavailable\r\n${crawlerAgent(req.headers['user-agent']) ? 'Retry-After: 3600\r\n' : ''}Connection: close\r\n\r\n`);
  });
  // declared before listen(): a request that arrives at once must not hit its temporal dead zone (P2)
  let closed = false;
  // Under the keeper the port is the keeper's: connections arrive through accept() instead of listen().
  if (cfg.listen !== false) await new Promise((yes, no) => { server.once('error', no); server.listen(port, '127.0.0.1', yes); });
  log(`${origin}${B}/  (data ${dataDir}, worlds ${registry.worlds.length}/${MAX_WORLDS}, running cap ${prod.maxRunning}, children ${range[0]}–${range[1]}, sign-in ${auth ? `Clerk for ${publicOrigin}` : 'dev names'}, build ${BUILD})`);

  // #5038: a moved world's Explore pictures are drawn ahead of its visitors, in the background, after a release and after
  // its places change (place-shots.mjs placeShotKeeper: one run at a time, its own process, never in a world's); a run
  // starts only with 2 GB beyond the worlds' floor free. On for the launcher run as a program (the host's), unless
  // SIM_PLACE_SHOTS_DRAW=0; off for one opened in a test.
  const shotKeeper = cfg.placeShotsDraw ? placeShotKeeper({ shots, dir: join(dataDir, 'place-shots'), log,
    worlds: () => registry.worlds.filter((w) => moved(w)).flatMap((w) => { const p = cutover?.publishedPlaces(w); return p?.places?.length ? [{ slug: w.slug, places: p.places }] : []; }),
    page: (slug) => `${publicOrigin}${wp(slug)}/`, canStart: () => memAvailableMb() >= (prod.minFreeMb ?? 0) + 2048 }) : null;
  // 27 Nov: the home page's picture of each listed world its owner gave none, drawn the same way (world-covers.mjs): one
  // at a time, never while Explore's pictures are being drawn, redrawn daily so it shows what was built since
  const coverKeep = cfg.placeShotsDraw ? coverKeeper({ covers, dir: join(dataDir, 'covers'), log, busy: () => !!shotKeeper?.status().running,
    worlds: () => [...registry.worlds, ...routeOnlyWorlds()].filter((w) => !w.fork && !isUnlisted(w) && thumbView(w).thumbnailSource !== 'owner' && !closing.has(w.slug))
      .map((w) => ({ slug: w.slug, targets: (w.routeOnly ? null : cutover?.publishedPlaces(w)?.places)?.map((p) => p.target) ?? [] })),
    page: (slug) => `${publicOrigin}${wp(slug)}/`, canStart: () => memAvailableMb() >= (prod.minFreeMb ?? 0) + 2048 }) : null;
  return {
    server, url: origin, registry, dataDir, auth: auth?.public ?? { provider: 'dev' }, build: BUILD,
    /** Keeper: a connection accepted on the public port, passed to this launcher. */
    accept(socket) { server.emit('connection', socket); socket.resume(); },
    /** Keeper, step 1: hold creations and operator changes, freeze the registry; no world runs here to report. */
    async prepareHandover() {
      if (phase !== 'active') throw new Error(`cannot prepare a handover while ${phase}`);
      phase = 'preparing'; let open; gate = { p: new Promise((r) => { open = r; }), open };
      registry.frozen = true;
      return { children: [], abandoned: [] };
    },
    /** Keeper: the next launcher failed before it served anyone; carry on as before. */
    resumeHandover() {
      if (phase !== 'preparing') return;
      phase = 'active'; registry.frozen = false; registry.save();
      const g = gate; gate = null; g.open();
      log('handover abandoned: serving on as before');
    },
    /** Keeper, step 3: the next launcher serves new connections; anything still arriving here is forwarded to it. Idle connections are NOT closed here: the proxy in front (Caddy) may be sending a request
     *  on one at this very instant, and a POST whose connection closes under it cannot be replayed (Caddy answers 502;
     *  measured 4 in ~9800 requests at one switch). Each connection instead closes cleanly after its next response
     *  (forward() answers with Connection: close), and whatever is still idle closes at exit. */
    retire() {
      phase = 'retired'; retiredTo = port; errors.flush();
      const g = gate; gate = null; g?.open();
    },
    /** Keeper: the next launcher could not go on (an older release's canary world): serve again as before. */
    async unretire() {
      if (phase !== 'retired') throw new Error(`cannot unretire while ${phase}`);
      phase = 'active'; retiredTo = null; registry.frozen = false; registry.save();
      log("the next launcher's canary failed: serving on as before");
      return null;
    },
    /** Keeper, step 4 (on the old launcher): stop one world for the next one. None runs here. */
    async releaseWorld() {
      if (phase !== 'retired') throw new Error('release before retire');
      return { status: NO_PROCESS.status };
    },
    /** Keeper, step 4 (on the new launcher): take the previous one's worlds over. None runs. */
    async takeOverAll() { return { worlds: {} }; },
    /** Open (non-upgraded) requests still being answered here. */
    busy() { let n = 0; for (const s of sockets) if (s.simBusy && !s.simUpgraded) n++; return n; },
    /** Stop. When systemd holds the port (keeper under socket activation, SIM_PORT_HELD=1), new connections wait in its
     *  backlog for the next keeper, so this launcher can end its own gently first: each connection ends after its next
     *  answer (Connection: close; none is cut under a request the proxy is sending), requests in flight finish, and only connections idle through `idleMs` (or anything after `drainMs`) are cut. Without
     *  a held port every moment here is refused connections, so it stops at once, as before. After a handover (`gentle`)
     *  the keeper's port is served by the next launcher, so that exit is gentle too. */
    close: async ({ drainMs = 3_000, idleMs = 1_500, gentle = process.env.SIM_PORT_HELD === '1' } = {}) => {
      if (closed) return; closed = true; shotKeeper?.close(); coverKeep?.close(); errors.flush();
      const live = () => [...sockets].filter((s) => !s.simUpgraded);
      if (gentle) for (const t0 = Date.now(); live().length && Date.now() - t0 < drainMs && (Date.now() - t0 < idleMs || live().some((s) => s.simBusy));) await new Promise((r) => setTimeout(r, 20));
      const done = new Promise((r) => server.close(() => r()));   // (Node's close() also cuts idle connections: only now)
      loopDelay.disable(); for (const s of sockets) s.destroy(); await done;
    },
  };
}

/**
 * Clerk mode from an env file, used by path only: a one-shot `node --env-file` child hands back just the public
 * settings (publishable key, issuer, authorized origins) for validation and the homepage. Nothing else in the file is read here or logged.
 */
export function clerkAuth(envFile, dataDir, publicOrigin, cfg = {}) {
  const satellite = satelliteSettings(cfg.clerkSatellite, cfg.clerkSignInUrl, publicOrigin, cfg.clerkLegacySatellites);
  if (!envFile) { if (satellite) throw new Error('launcher: Clerk satellite requires --auth-env'); return null; }
  const authorizedParties = authorizedPartiesOverride(cfg.clerkAuthorizedParties ?? process.env.CLERK_AUTHORIZED_PARTIES);
  const file = resolve(envFile);
  if (!existsSync(file)) throw new Error(`launcher: --auth-env file not found: ${file}`);
  const out = execFileSync(process.execPath, [`--env-file=${file}`, '-e', 'process.stdout.write(JSON.stringify({k:process.env.CLERK_PUBLISHABLE_KEY??"",i:process.env.CLERK_ISSUER_URL??"",a:process.env.CLERK_AUTHORIZED_PARTIES??""}))'], { encoding: 'utf8', env: { PATH: process.env.PATH, ...publicAuthEnvironment({ authorizedParties }) }, timeout: 10_000 });
  const { k, i, a } = JSON.parse(out);
  if (satellite && ![publicOrigin, new URL(satellite.signInUrl).origin, ...(satellite.legacyDomains ?? []).map(domain => `https://${domain}`)].every(origin => a.split(',').map(s => s.trim()).includes(origin))) throw new Error('launcher: CLERK_AUTHORIZED_PARTIES must include the canonical, legacy satellite and primary sign-in origins');
  let issuer; try { issuer = new URL(i); } catch {}
  if (!/^pk_(live|test)_[A-Za-z0-9+/=_-]+$/.test(k) || issuer?.protocol !== 'https:' || issuer.origin !== i || issuer.username || issuer.password || !/^[a-z0-9.-]+$/.test(issuer.hostname)) throw new Error('launcher: the --auth-env file must set CLERK_PUBLISHABLE_KEY and CLERK_ISSUER_URL (https origin)');
  return {
    child: { ...(authorizedParties === undefined ? {} : { authorizedParties }), envFile: file, registryPath: join(resolve(dataDir), 'accounts.sqlite'), ...(satellite ? { satellite } : {}) },
    public: { provider: 'clerk', clerkPublishableKey: k, clerkIssuer: i, authenticationOrigin: publicOrigin, ...(satellite ? { clerkSatellite: satellite } : {}) },
  };
}

/**
 * One generation under the keeper (keeper.mjs): connections and handover steps arrive as IPC messages.
 *   conn (+ socket)  a connection on the public port          prepare → prepared {children}   resume
 *   retire           the next generation serves now           release {id, slug} → released {id, ok}
 *   take-over        adopt → own every world (asks release)   exit                            (keeper is gone: stop)
 */
function serveKeeper(l, stop) {
  process.on('message', (m, handle) => {
    if (!m || typeof m !== 'object') return;
    if (m.t === 'conn') { if (handle) l.accept(handle); return; }
    const reply = (p) => p.then((r) => process.send({ t: `${m.t}-done`, id: m.id, ok: true, ...r }), (e) => process.send({ t: `${m.t}-done`, id: m.id, ok: false, error: e.message }));
    if (m.t === 'prepare') reply(l.prepareHandover());
    else if (m.t === 'resume') l.resumeHandover();
    else if (m.t === 'retire') l.retire();
    else if (m.t === 'release') reply(l.releaseWorld().then((st) => ({ slug: m.slug, status: st.status })));
    else if (m.t === 'take-over') reply(l.takeOverAll());
    else if (m.t === 'unretire') reply(l.unretire().then(() => ({ slug: m.slug ?? null, port: null })));
    else if (m.t === 'exit') {
      // the last forwarded responses finish (up to 10 s), then this generation is gone
      const t0 = Date.now(); const done = () => (l.busy() === 0 || Date.now() - t0 > 10_000 ? stop('handed over', true) : setTimeout(done, 100)); done();
    }
  });
  process.on('disconnect', () => stop('keeper gone'));
  process.send({ t: 'ready', build: l.build, pid: process.pid });
}

if (isMain(import.meta.url)) {
  const argv = process.argv.slice(2);
  const flag = (k) => { const i = argv.indexOf(`--${k}`); return i >= 0 ? argv[i + 1] : undefined; };
  const range = flag('range')?.split('-').map(Number);
  const underKeeper = process.env.SIM_KEEPER === '1' && typeof process.send === 'function';
  try {
    const num = (k) => (flag(k) === undefined ? undefined : Number(flag(k)));
    const l = await openLauncher({ port: num('port'), dataDir: flag('data'), range: range?.length === 2 ? range : undefined,
      publicOrigin: flag('public-origin'), clerkSatellite: flag('clerk-satellite'), clerkLegacySatellites: flag('clerk-legacy-satellites'), clerkSignInUrl: flag('clerk-sign-in-url'), authEnvFile: flag('auth-env') ?? flag('auth-env-file'), devAuth: argv.includes('--dev-auth') ? true : undefined,
      maxWorlds: num('max-worlds'), maxRunning: num('max-running'), minFreeMb: num('min-free-mb'), worldHeapMb: num('world-heap-mb'), worldsMemMb: num('worlds-mem-mb'), createLimit: num('create-limit'), diskMinFreeMb: num('disk-min-free-mb'),
      marsWebDir: flag('mars-web'), templatesDir: flag('templates-dir'), v2TemplatesDir: flag('new-engine-templates'), cobuilders: argv.includes('--cobuilders') ? true : undefined, v2Create: argv.includes('--create-on-new-engine') ? true : argv.includes('--no-create-on-new-engine') ? false : undefined, webDir: flag('web'), base: flag('base'), oldWorldsRoot: argv.includes('--old-worlds-root') ? true : undefined,
      placeShotsDraw: process.env.SIM_PLACE_SHOTS_DRAW !== '0',
      ...(underKeeper ? { listen: false } : {}) });
    let stopping = false;
    const stop = (why, gentle) => { if (stopping) return; stopping = true; console.log(`[launcher] ${why}: stopping…`); void l.close(gentle ? { gentle } : {}).then(() => process.exit(0)); };
    for (const sig of ['SIGINT', 'SIGTERM']) process.on(sig, () => stop(sig));
    if (underKeeper) serveKeeper(l, stop);
  } catch (e) { console.error(`[launcher] refused: ${e.message}`); process.exitCode = 1; if (underKeeper) process.disconnect?.(); }
}
