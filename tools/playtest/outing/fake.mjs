// A scripted mind in the place of an agent's session (outing.mjs --fake): the same outing with the same runner, record and
// client commands, and no model. The first name drives, as `help drive` says it; each waits for what its own listener and the
// client's answers say, as an agent does, and calls the others by name. On the way to the third stop (or the last) a rider has the car stop. Its commands and what they answer come out as a session's events do.
import { setTimeout as sleep } from 'node:timers/promises';

/** Where the driver takes them, by name; at each everybody gets out, walks a little, speaks, and gets in again. */
export const STOPS = (process.env.FAKE_STOPS ?? 'Bombay Beach,the cafe,the pier,the inn').split(',');
const quoted = (w) => (/^[\w:.,=-]+$/.test(w) ? w : `'${w.replaceAll("'", "'\\''")}'`);
export const lastJson = (s) => { for (const l of String(s).trim().split('\n').reverse()) { try { return JSON.parse(l); } catch { /* not JSON */ } } return null; };

/** `row()`: the newest row of track.jsonl. → a session as liveSession's: {say(words, {onEvent}), close()} */
export function fakeMind({ seat, names, row, onBetween, stops = STOPS }) {
  const drives = seat.name === names[0], others = names.filter((n) => n !== seat.name), heard = [], failed = [];
  let n = 0, sink = onBetween, closed = false, car = null;
  const cli = async (...words) => {
    const id = `fake-${seat.name}-${++n}`, to = sink;
    to({ type: 'assistant', message: { content: [{ type: 'tool_use', id, name: 'Bash', input: { command: `node ~/.souls/soul.mjs ${words.map(quoted).join(' ')}` } }] } });
    const r = await seat.cli(words);
    to({ type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: id, content: r.out.slice(0, 8000) }] } });
    return lastJson(r.out) ?? { ok: false, raw: r.out.slice(-300) };
  };
  const tell = (text) => sink({ type: 'assistant', message: { content: [{ type: 'text', text }] } });
  /** With a listener open the client answers at once what takes long, still running: then its receipt is waited on. */
  const act = async (what) => {
    let a = await cli('act', what, '--wait');
    for (let k = 0; k < 14 && a.sequence && (a.stillRunning || a.phase === 'running'); k++) a = { sequence: a.sequence, ...(await cli('receipt', String(a.sequence), '--wait')) };
    // a drive that a rider stopped, or that something stood in the way of, ends `stopped-short`: it is not there yet
    if (what.startsWith('drive:') && a.reason !== 'completed') { await sleep(8000); return false; }
    return a.ok !== false && a.phase !== 'refused' && !a.stillRunning;
  };
  const inCar = () => names.filter((k) => row()?.souls?.[k] === 'in the car');
  const until = async (is, s) => { for (const end = Date.now() + s * 1000; Date.now() < end && !closed; await sleep(300)) if (is()) return true; return is(); };
  const again = async (times, what) => { for (let k = 0; k < times && !closed; k++) { if (await act(what)) return true; await sleep(2000); } return false; };
  const listen = async () => {
    while (!closed) {
      const { out } = await seat.cli(['next', '--within', '60s']);
      for (const l of out.split('\n')) { const e = lastJson(l); if (e?.kind) { heard.push({ ...e, came: Date.now() }); onBetween({ type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: 'listener', content: l }] } }); } }
      await sleep(200);
    }
  };
  /** The driver's words, as this one's own listener brought them, since `from`. */
  const told = (words, from) => heard.some((e) => e.came > from && JSON.stringify(e).includes(words));
  const did = async (what, ok) => { if (!(await ok)) { failed.push(what); tell(`FAKE FAILED: ${seat.name} ${what}`); } };

  async function outing() {
    car = (await cli('find', 'car')).found?.find((f) => /open.car/.test(`${f.kind} ${f.name}`))?.id; if (!car) return tell('FAKE FAILED: `find car` gives no car');
    const getIn = `${drives ? 'ride' : 'board'}:${car}`;
    let from = Date.now();
    if (drives) await cli('say', `${others.join(' and ')}, get in, I will drive.`);
    await did('gets in', again(6, getIn));
    for (const [i, stop] of stops.entries()) {
      if (closed) return;
      if (drives) {
        await did(`has everybody aboard before ${stop}`, until(() => inCar().length === names.length, 60));
        await did(`drives to ${stop}`, again(4, `drive:${stop}`));
        await cli('say', `${others.join(' and ')}, we are at ${stop}. Hop out!`);
      } else {
        if (i === Math.min(2, stops.length - 1) && seat.name === names[1]) {
          await until(() => row()?.goes && inCar().length === names.length, 90); await sleep(12_000);
          await did(`stops the car on the way to ${stop}`, again(3, `carrier:stop:${car}`));
          await did('sees it stand', until(() => row()?.goes === false, 20));
          await cli('say', `${names[0]}, please wait a moment here, then drive on.`);
        }
        await did(`hears the driver say that they are at ${stop}`, until(() => told(`we are at ${stop}`, from), 600));
        await did(`is told by its listener that the car stands at ${stop}`, until(() => heard.some((e) => e.what === 'ride-stands' && e.came > from), 30));
      }
      from = Date.now();
      await did(`gets out at ${stop}`, again(8, 'rise'));
      await did(`sees everybody out at ${stop}`, until(() => !inCar().length, 60));
      const p = row()?.souls?.[seat.name], k = names.indexOf(seat.name) % 3;
      if (Array.isArray(p)) await cli('walk', `${(p[0] + [2, -3, 3][k]).toFixed(1)},${(p[1] + [3, 2, -2][k]).toFixed(1)}`, '--wait');
      await cli('say', `${others[i % others.length]}, so this is ${stop}.`);
      await sleep(8000);
      await did(`gets in again at ${stop}`, again(6, getIn));
    }
    await did('has everybody aboard in the end', until(() => inCar().length === names.length, 60));
    tell(failed.length ? `FAKE ENDED, ${failed.length} failed: ${failed.join('; ')}` : 'FAKE ENDED, nothing failed');
  }
  return {
    close: () => { closed = true; },
    async say(words, { onEvent = () => {} } = {}) {
      const at = Date.now(); sink = onEvent;
      try { if (n === 0) { await cli('help', 'skill'); await cli('look'); listen(); } else await outing(); } finally { sink = onBetween; }
      return { ms: Date.now() - at, answered: true };
    },
  };
}
