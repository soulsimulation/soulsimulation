# The served client without a release

The worlds on the machine answer their client addresses from one folder, `/usr/local/lib/souls/client`, read on each
request, so a new Soul client can take its place there and no world, gateway or page restarts (K43,
[who moves what](../process/versioning.md#who-moves-what)). `client-ship.yml` does it:

```
gh workflow run client-ship.yml --ref main -f version=<x.y.z>                                  # a dry run: every check, nothing changed
gh workflow run client-ship.yml --ref main -f version=<x.y.z> -f dry_run=false
gh workflow run client-ship.yml --ref main -f version=<the one before> -f step=back -f dry_run=false
```

**What it serves.** Only the client the pin on main names (`v2/client/release.json`), taken by its hash; `version` must
be that one, and above the client served now. The folder then holds what a release of that pin would have put there:
the pin's window, and the Souls release and protocol the folder named before. The oldest client the worlds accept stays
as it is: that moves only with a Souls release.

**It stops, with nothing changed,** when the version is not the pin's; when a release, an install or a rollback runs or
waits, or anything holds `release.lock` on the machine (the job takes that lock itself, without waiting, and holds it
from its first look at the folder until its last check, so a release that starts meanwhile is refused); when the
release the worlds run has no tag `v<release>` yet, or the client's kit is not in it (such a client goes out with the
next release); and when the file, the folder's release, client, protocol or oldest accepted client is not the one
expected. Once the client is switched a world must name it, else the folder before is put back. `ship.no-answer` is the
one stop that leaves it open: the connection broke, so look at what the site serves first.

**A run the machine broke off** between the two renames (it went down in that instant) leaves no served folder: the
site names no client, and `client.previous` holds the one before. The next real run sees that, puts it back under the
same lock, says so and goes on; a dry run only says it (`ship.broken-off`). Was it a release's move that broke off, it
changes nothing (`ship.live-unknown`): that release has to be finished.

**One step back** goes to the client the last such run replaced, under the same Souls release (kept as
`client.previous`), and only while the pin lists it by the same hash. It helps homes that have not taken the later
client yet. A client never goes back by itself, so a home that has taken it keeps it: for those only a newer client
helps. The pin stays as it is, so the next Souls release serves the later client again unless the pin changes first.

**What it leaves alone.** The chat-app connector ([runbook/mcp.md](../../v2/docs/runbook/mcp.md)) runs a copy of its own, which only a
release replaces: chat-app users keep the old client, and the last line of every run says so. A release started on a
commit from before the pin moved puts the earlier client back.

The parts: `v2/tools/ops/release/client-ship.mjs` decides on the runner and sends the file; `v2/client/served/switch.mjs
--live` switches the folder on the machine. The job has a concurrency group of its own: in `release`, a run that comes
to wait would take the place of a release already waiting.
