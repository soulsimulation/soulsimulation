# The machines, written down and sized (O14)

How a machine's facts are read, what the goal costs to run, and how worlds run on more than one machine. This page
records and prices. It buys nothing and touches no machine.

**Privacy.** Machines appear under neutral labels only. This page never names a machine's host, address, user,
provider or provider id; those stay in the owner's private record. The prices below come from public price lists,
and the page does not say which provider, if any, a machine on it is with.

## The facts line

`v2/tools/ops/machine-facts.sh` prints one line of a Linux machine's facts. It only reads (`/proc`, `/sys`, `nproc`,
`df`, `uname`, `stat`, `systemctl`) and writes nothing. It prints no host name, address, interface name or mount path,
and cuts the kernel release to its version number, since a provider's kernel release can name the provider. The owner
runs it on each machine and returns the line:

```sh
bash v2/tools/ops/machine-facts.sh
```

| Field | Meaning |
|---|---|
| `cores` | Processors online (`nproc --all`) |
| `mem_gb` | Memory, GiB |
| `disks` | Whole disks of 1 GB or more: size in GB, `ssd` or `hdd` as the kernel reports it |
| `fs_gb` | Real filesystems: `size:free` in GiB, largest first, no mount paths |
| `root_free_gb` | Free space on the root filesystem, GiB |
| `link_mbit` | Fastest physical interface's speed, Mbit/s (`unknown` for virtual links) |
| `kernel`, `systemd`, `cgroup` | Kernel version, systemd version (`none` if absent), cgroup `v2` or `v1` |

The script reads Linux only; on macOS it prints `unsupported=Darwin`.

Its output on a Linux test machine (Ubuntu 24.04 with systemd, run read-only, 18 Nov 2026):

```text
machine-facts/1 cores=2 mem_gb=1.9 disks=107G-hdd,21G-hdd fs_gb=97:92 root_free_gb=92 link_mbit=unknown kernel=6.8.0 systemd=255 cgroup=v2
```

## The goal, priced

Prices fetched 18 Nov 2026 from each source's live page; monthly, excluding tax. The sizing was worked out when the
engine was designed; none of it is measured.

| Item | Price (18 Nov 2026) | Source |
|---|---|---|
| Dedicated server, 8 cores, 64 GB, 1 Gbit, unlimited traffic | €79 to €99 a month, €49 set-up | https://www.hetzner.com/dedicated-rootserver/matrix-ax/ |
| Dedicated server, 6 cores, 64 GB, 1 Gbit | €59 a month, no set-up | same |
| Dedicated server, 16 cores, 128 GB, 1 Gbit | €159 to €259 a month, €129 set-up | same |
| 10 Gbit link add-on for those servers | €43 a month; 20 TB out included, then €1 a TB; the addresses change | https://docs.hetzner.com/robot/general/pricing/price-list-for-additional-products https://docs.hetzner.com/robot/dedicated-server/network/10g-uplink/ |
| Dedicated server, 8 cores, 64 GB, 3 Gbit unmetered and guaranteed | $198 a month; set-up $198 | https://us.ovhcloud.com/bare-metal/advance/ |
| Object storage A | $0.015 a GB-month; writes $4.50 a million, reads $0.36 a million; no charge for bytes out; free each month 10 GB, 1 million writes, 10 million reads | https://developers.cloudflare.com/r2/pricing/ |
| Object storage B | $6.95 a TB-month; ordinary calls free; bytes out free to three times what is stored, then $0.01 a GB | https://www.backblaze.com/cloud-storage/pricing |
| Object storage C | €6.49 a month with 1 TB stored and 1 TB out; requests free; then €1 a TB out | https://www.hetzner.com/storage/object-storage/ |

| | One world: 1,000 agents, 20,000 viewers | 100 quiet worlds |
|---|---|---|
| Simulation and gateway | Under 2 cores (worked out), about 1 GB (a guess): one 8-core, 64 GB server, €79 to €99 | The same server. Asleep: nothing. All awake at 60 to 100 MB each: 6 to 10 GB of 64 |
| Viewers | 20,000 at 10 kB/s is 1.6 Gbit/s at peak; one 1 Gbit link carries about 12,000. 52 to 65 TB a month (worked out). Either the 10 Gbit add-on (€43 + €32 to €45 over 20 TB = €75 to €88), or one 3 Gbit server carrying everything ($198), or two to three 1 Gbit cache servers (€59 to €99 each), or a CDN with no request fee (decided 18 Nov 2026: Cloudflare) | None |
| History | 0.75 GB a day, 274 GB a year: $4.11 a month on storage A, $1.90 on storage B, for each year kept | Under $1 |
| Uploads, one every 10 s while busy | 259,200 a month: inside storage A's free million (else $1.17); free on B and C | Near nothing |
| **Total a month** | **About €155 to €190 with the 1 Gbit server and the 10 Gbit add-on, or about $200 to $205 with the 3 Gbit server** | **About €80 to €100** |

## The machines list

Worlds on more than one machine (#6537) start from one root-owned file beside the service's other settings,
`/etc/souls/machines.json` (`SOULS_MACHINES` names another). Nothing else may add a machine.

```json
{ "schema": "souls/machines/1", "machines": {
    "m1": { "address": "10.0.0.1", "memory_bytes": 68719476736, "accepts": false },
    "m2": { "address": "10.0.0.2", "memory_bytes": 68719476736, "accepts": true, "origin_port": 7320 } } }
```

Each machine has a neutral name, its private IPv4 address (a literal, never a name; each address once), its memory,
whether it accepts new worlds, and optionally the port of its own viewers' origin (default 7320). A machine knows its
own name from `SOULS_MACHINE`, which must be a listed one wherever the list is present.

The file must be root's alone: owned by root (`chown root`) and writable by neither its group nor others (`chmod 644`
or tighter). Whoever can write it names the addresses every reader dials, so a list that fails this is refused like a
malformed one. (`SOULS_MACHINES_OWNER=<uid>` names another owner for a test or a stand-in that does not run as root.)

A world's route (`souls/world-routes/1`) may name its machine: `"machine": "m2"`. A route that names none is on this
machine, so a routes file from before the list is valid unchanged. One check, `gatewayOf` (in
`tools/world-launcher/world-machines.mjs`, exported by `v2/tools/origin/world-routes.mjs` too), decides which gateway each reader of the routes may dial (the viewers' origin and
the agents' relay, the launcher's fence, the chat-app connector's worlds):

- a world here: loopback, or this machine's own listed address;
- a world on another machine: exactly the listed address of the machine its route names;
- anything else is refused as before (`world-routing-unconfigured`): an unlisted address, an unlisted machine, a
  route that names one machine and points at another, any scheme but `http`.

The launcher and the connector dial a world here at `127.0.0.1` only (a route's `127.0.0.1` or `localhost`, with a
port), exactly as before the list existed; the list adds the listed addresses and nothing else (`dialOf`).

A request never names an upstream: the host comes only from the two root-owned files. The list is read once at a
program's start. With no list every reader behaves as it did before the list existed.

**A list that is present and refused** (not root's alone, not JSON, a wrong entry, this machine not in it) fails safe
and says so. Each program writes one line to its log at start, `machines-unconfigured: the machines list is refused
(<why>)`, and the origin's and the relay's figures carry `"machines": "unconfigured"` (`listed` or `none` otherwise).
Worlds on this machine are served and dialled as with no list. A world whose route names a machine answers
`503 machines-unconfigured` (`no-store`) on every path, its stream and history included: never a file that happens to
lie at its path on this machine's disk. The connector still starts, with the worlds on this machine. Fix the file
and restart the programs (`souls-origin`, `souls-agents`, the launcher, `souls-mcp`).
The stream of a world on another machine: [viewer cache](../viewer-cache.md#a-world-on-another-machine).

**The host agent** (`souls-host.service`, `v2/tools/ops/host-agent/host.mjs`, #6538) is the one service on a world
machine the directory talks to: `POST /v1/<verb>` with the machine's host key (`/etc/souls/host.key`, made once by the
install), from loopback or the listed address of the machine `SOULS_HOST_DIRECTORY` names, on port 7340 of loopback and
of the machine's own listed address. Its verbs, and no others: `request` (a placement or archive request, run in turn),
`status` (whether a world's name and lineage were placed here, by the directory's own rule), `tokens` (a world's
`tokens` and `tokens.souls`, answered after the folder's sync), `presence` (one grant, asked of the world's gateway
control socket), `souls` (what the world's `health.json` counts, and its age), `facts` (the facts line and the
slice's four numbers), `route` (the front's route of a world on another machine) and `placing` (how many requests it
holds, and whether a release has paused new worlds here: then a new `request` is refused `host-worlds-paused` and every
other verb is answered, #9694). Anything else is refused by name (`host-key-refused`, `host-verb-unknown`, `host-world-invalid`,
`host-world-unknown`, `host-body-too-large`, `host-source-unlisted`, ...), logged without the key or the body. The
install enables and starts it.

**The directory calls only host agents** (#6591, `v2/crates/directoryd/src/host.rs`): for every machine, this one too
(over loopback), it asks for a placement or an archive (`request`), whether a create was placed (`status`), writes a
world's `tokens` and `tokens.souls` (`tokens`), asks a Soul's presence (`presence`) and the list's Souls (`souls`). It
holds no world's folder and no placement folder: its unit may write only its own folders. A new world goes to the
first machine of the list marked `accepts`, written in its row as `machine` (none: this machine); a placed one is
recorded with its instance and machine in the directory's own copy of the map (`DIRECTORYD_PLACED`). A create's
`request` carries what its placement places it from (#7105): the stored create, the name's record and the list row's
name, lineage, zone and creator. No machine reads the directory's store or holds a copy of it; a request with none is an
archive request only. The placement re-reads them after writing its status (rule 10 of the list), so each call names
how long they hold on the agent's own clock (`for_s`, at most 60 s; `placement-records-stale` past it, and the next
click sends them again): set when the request is sent, so the re-read ends at least 60 s before rule 10 could end the
create, and no placement is asked in a create's last two minutes. A world ships its history to the machine's bucket if
its secrets file names one, else to the directory's folder on the directory's own machine; on another machine with no
bucket it ships nowhere. Keys: this
machine's `/etc/souls/host.key`, another's `/etc/souls/hosts/<name>.key`, read once at start; a listed machine with no
key refuses the start. Limits: 2 s for `presence`, `souls` and `status`, 10 s for `tokens`, 300 s for `request`. A
machine that does not answer is marked down: its calls fail at once until a probe hears it again, so it never holds
another machine's worlds. Its worlds list no Souls, a pairing there is refused `world-starting`, and a revoke there is
refused `tokens-file` and owed to the copier, which writes it once the agent answers. The owner a tokens file was last
written with is kept in memory only: after a restart the first owner comes from the store.

The directory from another machine (#6539): with `--machines /etc/souls/machines.json --machine <its machine>` the
directory listens on that machine's listed address too (the port of `--listen`) and answers there only a listed
machine; any other source is answered `403 {"refused":"not-a-listed-machine"}`. A world placed on another machine is
given that address (`place-world.sh --directory <address>:<port>`, which takes only a listed address) for its owner's
messages and its creator's sign-in. Stand-in: `v2/tools/ops/tests/directory-remote.sh`.

A world's gateway on another machine (#7348): on a machine of a list of more than one, `place-world.sh` (with
`SOULS_MACHINE`) gives the gateway `--machines /etc/souls/machines.json --machine <this machine>`, and it listens on this
machine's listed address too, at its own port, where machine 1's front and relay reach it by the world's route (#6540).
There it answers only a listed machine (403 `not-a-listed-machine` to any other, nothing read); a public listed address
refuses start, and loopback is a listed address only in a stand-in. So every placed world's port is open on the private
address, to the listed machines alone. Stand-in: `v2/tools/ops/tests/two-machines.sh`.

Not yet covered, a later task of the plan: install, release and health on every machine (#6541). Today's launcher uses the same check: its world
list asks a world's gateway, and its own relay of a world's agent paths dials it, at the listed address of the world's
machine.
