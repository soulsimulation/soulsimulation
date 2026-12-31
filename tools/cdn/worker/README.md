# God upload CDN

`god-uploads.js` is the module Worker for `cdn.soul.game/w/*` (route on the soul.game zone), with the R2 binding
`ASSETS` → bucket `soul-game-assets`. What it serves, its settings, its deploy and its rollback:
[docs/operations/cdn.md, The uploads Worker](../../../docs/operations/cdn.md#the-uploads-worker).

Old slug keys remain valid: the root launcher must retain those slug aliases. Never redirect authenticated agent APIs
across origins as a substitute for launcher aliases. The upstream is soul.game itself: souls.game and sim.eden.art (an
old domain) redirect every request there, and the Worker refuses a redirect, so it must never name either.

## Checks

After a deploy, run the verifier against an authorized scratch god folder. It uploads one fresh small GLB but does not
place or define it in the world. The folder can name either allowed app origin and `/w/<slug>/` or `/worlds/w/<slug>/`.
The verifier exercises miss, immediate R2 hit, cache hits, hash refusal and exact CORS for both origins.

```sh
node --test tools/cdn/worker/god-uploads.test.mjs
node tools/cdn/worker/verify-worker.mjs --self-test --out .local/cdn-self-test.json
node tools/cdn/worker/verify-worker.mjs --god /path/to/authorized/scratch-god --out .local/cdn-live.json
```

Walk the real client and check that static and uploaded assets render without CORS failures. A loopback receipt proves
the handler contract; it does not prove the Cloudflare deployment or a browser's live rendering. No Origin or any other
Origin gets no allow-origin header, on OPTIONS, HEAD, 304, errors and cached replies too. Cached bytes are shared, but
responses bind CORS to the current request and vary on Origin.

## Temporary origin-only release

If external CDN configuration cannot be completed, build the release with `SIM_GOD_UPLOADS_CDN=0` to serve uploads
from the world origin. If static bucket CORS is also unavailable, use `SIM_ASSETS_CDN_ENABLED=0`. These are build
settings, so changing them after a build does not alter the shipped app. A prebuilt artifact must match the settings.
Record the fallback in the release receipt and verify origin asset rendering. Re-enable only in a newly built,
verified release.
