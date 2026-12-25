# live-read.sh: reads only. As root on the machine: node, no package. Numbers for each world, awake or not, and the machine.
# ground: tiles of 64 m in one piece in its newest checkpoint and their MB (in blocks: 0); 16 MB is the most of an edit.
# whole grounds: the log's records that hold 100 tiles or more, each a time the ground was made, enlarged or made smaller
# in one piece (a new world's first is its import), and those after the newest checkpoint. Fullest minute: see grounds().
# DIRS="<world folder> ..." reads those folders alone, no units.
node - <<'N'
const fs = require('fs'), { execFileSync } = require('child_process');
const root = process.env.WORLDS_ROOT || '/var/lib/souls/worlds', MB = 1048576, mb = (n) => Math.round(n / MB);
const read = (f) => { try { return fs.readFileSync(f, 'utf8'); } catch { return ''; } };
const show = (u, p) => execFileSync('systemctl', ['show', u, '-p', p, '--value'], { encoding: 'utf8' }).trim();
let named = {};
try { named = JSON.parse(read('/etc/souls/placement-data/authority.json')).worlds || {}; } catch {}
const known = Object.fromEntries(['eden', 'mars-college-2027'].filter((s) => named[s]).map((s) => [named[s].instance, s]));
// A tile holds its heights as a byte string of 16,900 (65 x 65 x 4) and its classes as one of 4,096.
function tiles(dir) {
  const all = fs.readdirSync(dir + '/checkpoints').filter((f) => /^ckpt-\d+$/.test(f)).sort();
  if (!all.length) return NaN;
  const b = fs.readFileSync(dir + '/checkpoints/' + all.at(-1)), h = Buffer.from([0x59, 0x42, 0x04]);
  let n = 0, at = 0;
  while ((at = b.indexOf(h, at)) >= 0) {
    const e = at + 3 + 16900;
    if (b[e] === 0x59 && b[e + 1] === 0x10 && b[e + 2] === 0x00) { n++; at = e + 3 + 4096; } else at++;
  }
  return n;
}
// The records after the cut: [length, previous checksum, checksum, bytes], little-endian. Only those that can hold a tile
// are read. The fullest minute: the changes of land in one minute of its history and about how many MB they put into it.
// An own world's minute takes the tiles its records hold; a copy's or a template's takes the WHOLE ground at each change.
// When a change happened, in the world's own microseconds: a change is written {1: its number, 2: when, 3: {its cause}, ...}.
function time(b) {
  for (let i = 0; i + 11 < b.length; i++) {
    if (b[i] !== 2) continue;
    const size = { 0x19: 2, 0x1a: 4, 0x1b: 8 }[b[i + 1]], e = i + 2 + (size || 0);
    if (size && b[e] === 3 && (b[e + 1] === 0xa1 || b[e + 1] === 0xa2)) return Number(BigInt('0x' + b.subarray(i + 2, e).toString('hex')));
  }
  return NaN;
}
function grounds(dir, now, fork) {
  const f = dir + '/log', cut = fs.existsSync(f + '.cut') ? fs.readFileSync(f + '.cut') : null, end = fs.statSync(f).size;
  let n = cut ? Number(cut.readBigUInt64LE(0)) : 0, at = cut ? Number(cut.readBigUInt64LE(8)) : 32;
  const ck = fs.readdirSync(dir + '/checkpoints').filter((x) => /^ckpt-\d+$/.test(x)).sort().at(-1), point = ck ? Number(ck.slice(5)) : 0;
  // Its minutes count from its own first change: any stored minute's name says where they begin.
  let phase = 0;
  const kept = dir + '/history/bundles';
  for (const day of fs.existsSync(kept) ? fs.readdirSync(kept) : []) for (const x of fs.readdirSync(`${kept}/${day}`)) if (/^\d{20}/.test(x)) phase = Number(BigInt(x.slice(0, 20)) % 60000000n);
  const fd = fs.openSync(f, 'r'), head = Buffer.alloc(12), h = Buffer.from([0x59, 0x42, 0x04]), out = { all: 0, bytes: 0, after: 0, afterBytes: 0, tail: 0 }, minutes = new Map();
  while (at + 12 <= end) {
    fs.readSync(fd, head, 0, 12, at);
    const len = head.readUInt32LE(0);
    if (!len || len > 64 * MB || at + 12 + len > end) break;
    if (n >= point) out.tail += len;
    if (len > 16900) {
      const b = Buffer.alloc(len);
      fs.readSync(fd, b, 0, len, at + 12);
      let t = 0, i = 0;
      while ((i = b.indexOf(h, i)) >= 0) { const e = i + 16903; if (b[e] === 0x59 && b[e + 1] === 0x10 && b[e + 2] === 0) { t++; i = e + 4099; } else i++; }
      if (t >= 100) { out.all++; out.bytes += len; if (n >= point) { out.after++; out.afterBytes += len; } }
      const us = t ? time(b) : NaN;
      if (us >= 0) {
        const m = Math.floor((us - phase) / 6e7), was = minutes.get(m) || [0, 0];
        minutes.set(m, [was[0] + 1, was[1] + t + (fork ? (t >= 100 ? t : now) : 0)]);
      }
    }
    at += 12 + len; n++;
  }
  fs.closeSync(fd);
  const full = [...minutes.values()].sort((x, y) => y[1] - x[1])[0] || [0, 0];
  return `whole grounds in the log ${out.all} (${mb(out.bytes)} MB), after the last checkpoint ${out.after} (${mb(out.afterBytes)} MB of ${mb(out.tail)} MB); fullest minute in the log ${full[0]} changes of land, about ${mb(full[1] * 21005)} MB of 144`;
}
// How the saving of its public history stands (health.json); the largest of its saved minutes, unpacked, and how often
// that minute holds a whole ground; and the minutes that are stored but were not copied here. A minute over 144 MB is
// stored, stops the saving (`stopped (history-inflate)`) and is refused at the next start.
const zlib = require('zlib'), MOST = 144 * MB;
function history(dir) {
  const size = (f) => { try { return fs.statSync(f).size; } catch { return 0; } };
  // The words of this fault can be hundreds of MB long: the file is searched in pieces, never read whole.
  let state = '?', fault = '', long = 0;
  try {
    const fd = fs.openSync(dir + '/health.json', 'r'), b = Buffer.alloc(8 * MB), key = '"archive":{"state":"';
    long = fs.fstatSync(fd).size;
    for (let p = 0; p < long; p += b.length - 300) {
      const t = b.toString('latin1', 0, fs.readSync(fd, b, 0, b.length, p)), i = t.indexOf(key);
      if (i < 0) continue;
      const m = t.slice(i, i + 300).match(/"state":"(\w+)"(?:,"fault":"([\w-]+))?/);
      if (m) [, state, fault] = m;
      break;
    }
    fs.closeSync(fd);
  } catch {}
  const at = dir + '/history/bundles', all = [];
  for (const day of fs.existsSync(at) ? fs.readdirSync(at) : []) for (const f of fs.readdirSync(`${at}/${day}`)) if (f !== 'index') all.push([fs.statSync(`${at}/${day}/${f}`).size, `${at}/${day}/${f}`]);
  all.sort((x, y) => y[0] - x[0]);
  let most = 0, times = 0;
  for (const [, f] of all.slice(0, 3)) {
    let b;
    try { b = zlib.inflateRawSync(fs.readFileSync(f), { maxOutputLength: MOST }); } catch (e) { if (e.code === 'ERR_BUFFER_TOO_LARGE') most = MOST + 1; continue; }
    if (b.length <= most) continue;
    let t = 0, i = 0;
    const h = Buffer.from([0x59, 0x42, 0x04]);
    while ((i = b.indexOf(h, i)) >= 0) { const e = i + 16903; if (b[e] === 0x59 && b[e + 1] === 0x10 && b[e + 2] === 0) { t++; i = e + 4099; } else i++; }
    [most, times] = [b.length, t];
  }
  const waits = new Set(read(dir + '/history.pending').split('\n').filter((l) => l.startsWith('bundles/') && !l.endsWith('/index') && !size(`${dir}/history/${l}`)));
  return `history ${state}${fault ? ' (' + fault + ')' : ''}, health.json ${mb(long)} MB, ${all.length} minutes, the largest ${most > MOST ? 'over 144' : mb(most)} MB of 144 with ${times} tiles, ${waits.size} stored and not copied`;
}
// A world made from a template or as a copy goes on without its saved history where another is refused at its start.
const made = (dir) => { try { return JSON.parse(read(dir + '/world.json')).fork ? ' (from a template or copy)' : ''; } catch { return ' (world.json not read)'; } };
if (process.env.DIRS) { for (const d of process.env.DIRS.split(' ')) console.log(`ground ${tiles(d)} tiles; ${grounds(d, tiles(d), made(d))}; ${history(d)}`); process.exit(0); }
// Every world's folder, running or not; the archived ones are only counted.
const names = fs.readdirSync(root + '/worlds').filter((n) => /^[0-9a-f]+-[0-9a-f]+-[0-9]+$/.test(n)), gone = names.filter((n) => fs.existsSync('/etc/souls/placement-data/archived/' + n));
const units = names.filter((n) => !gone.includes(n)).map((n) => `worldd@${n}.service`);
let run = 0;
for (const u of units) {
  try {
    const name = u.slice(7, -8), dir = `${root}/worlds/${name}`;
    if (show(u, 'ActiveState') !== 'active') {
      const state = show(u, 'ActiveState'), code = show(u, 'ExecMainStatus');
      console.log(`${known[name] || 'world ' + name.slice(0, 6)}${made(dir)}: ${state === 'inactive' && code === '75' ? 'asleep' : `NOT UP, ${state} ${show(u, 'SubState')}, last exit ${code}, restarts ${show(u, 'NRestarts')}`}; ground ${tiles(dir)} tiles; ${grounds(dir, tiles(dir), made(dir))}; ${history(dir)}`);
      continue;
    }
    run++;
    const g = '/sys/fs/cgroup' + show(u, 'ControlGroup');
    const st = read(`/proc/${show(u, 'MainPID')}/status`), of = (k) => mb(1024 * Number((st.match(new RegExp(k + ':\\s+(\\d+)')) || [])[1]));
    const n = tiles(dir), max = read(g + '/memory.max').trim();
    console.log(`${known[name] || 'world ' + name.slice(0, 6)}${made(dir)}: ground ${n} tiles ${(n * 21005 / MB).toFixed(1)} MB, log ${mb(fs.statSync(dir + '/log').size)} MB, now ${of('RssAnon')} MB, most ${of('VmHWM')} MB, limit ${max === 'max' ? 'none' : mb(max)} MB, kills ${(read(g + '/memory.events').match(/^oom_kill (\d+)/m) || [])[1]}, restarts ${show(u, 'NRestarts')}; ${grounds(dir, n, made(dir))}; ${history(dir)}`);
  } catch (e) { console.log(`a world could not be read: ${e.code || e.name}`); }
}
const mi = read('/proc/meminfo'), k = (x) => mb(1024 * Number(mi.match(new RegExp('^' + x + ':\\s+(\\d+)', 'm'))[1]));
const s = '/sys/fs/cgroup/souls.slice/memory.', c = (f) => { const v = read(s + f).trim(); return v === 'max' ? 'none' : v ? mb(v) : '?'; };
console.log(`machine: ${k('MemTotal')} MB, free for use ${k('MemAvailable')} MB; all worlds and gateways together ${c('current')} MB, at most ${c('peak')} MB, limit ${c('max')} MB; ${run} worlds run, ${units.length - run} do not, ${gone.length} archived`);
N
