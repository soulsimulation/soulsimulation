import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { WorldMotionHistory } from '../src/WorldMotionHistory.ts';
import { TakePeople } from '../../../mars/viewer/app/engine-view/take-replay.ts';
import { templateFromGltf } from '../../../mars/viewer/app/engine-view/people.ts';
import { CHARACTER_WIRE } from '../../../mars/viewer/app/engine-view/character-wire.ts';
import { Runtime } from '../../../mars/viewer/engine/runtime/runtime.ts';
import { Spatial } from '../../../mars/viewer/engine/spatial/service.ts';
import { emptyWorld, human } from '../../../mars/viewer/engine/world/factory.ts';
import { TakeRecorder } from '../../../mars/viewer/engine/take/recorder.ts';
import { openGround } from '../../../mars/viewer/engine/test/frame-fixtures.ts';
import { chunkOf } from '../src/v2-engine/takes.ts';
import { poseV1 } from '../../../mars/viewer/engine/social/pose.ts';
const DT = .05, ID = 'cold_join_wave';
async function glb(file: string) { const s = readFileSync(new URL('../../../mars/viewer/public/modular/environment/' + file, import.meta.url)), n = s.readUInt32LE(12), j = JSON.parse(s.subarray(20, 20 + n).toString()), bin = s.subarray(20 + n); j.materials = j.materials?.map(() => ({ pbrMetallicRoughness: { baseColorFactor: [.5, .5, .5, 1] } })); delete j.textures; delete j.images; delete j.samplers; let b = Buffer.from(JSON.stringify(j)); b = Buffer.concat([b, Buffer.alloc((4 - b.length % 4) % 4, 32)]); const h = Buffer.from(s.subarray(0, 20)); h.writeUInt32LE(20 + b.length + bin.length, 8); h.writeUInt32LE(b.length, 12); const out = Buffer.concat([h, b, bin]); return new GLTFLoader().parseAsync(out.buffer.slice(out.byteOffset, out.byteOffset + out.byteLength), ''); }
const template = (async () => { const wire = CHARACTER_WIRE.casual, g = await glb(wire.mesh); g.animations = (await glb(wire.clips)).animations; return templateFromGltf('cold-join-casual', g); })();
/** A wave from tick 100; `shift` moves it by so many ticks. */
function recording(early = false, reentry = false, shift = 0) { const scene = openGround(), w = emptyWorld('cold-join', scene); w.entities[ID] = human(ID, 0, 0); const rt = new Runtime(w, new Map([[poseV1.verb, poseV1]]), { spatial: new Spatial(scene) }, []), all = new TakeRecorder(rt, { rulesVersion: 'cold-join-v1' }); let rec = new TakeRecorder(rt, { rulesVersion: 'cold-join-v1' }), action: ReturnType<Runtime['submit']> | undefined; const chunks: {
    fromTick: number;
    toTick: number;
    take: ReturnType<TakeRecorder['finish']>;
}[] = []; for (let k = 0; k < 600; k++) {
    if (k === 100 + shift || reentry && k === 112 + shift) {
        action = rt.submit('pose_v1', { actor: ID, activity: 'wave', seconds: 2.5 });
        assert.equal(action.status, 'executing');
    }
    if ((early && k === 106 + shift) || (reentry && k === 118 + shift))
        rt.cancel(action!.id);
    rt.step();
    if (rt.tick % 20 === 0) {
        const take = rec.finish();
        chunks.push({ fromTick: take.startTick, toTick: take.startTick + take.ticks, take });
        if (rt.tick < 600)
            rec = new TakeRecorder(rt, { rulesVersion: 'cold-join-v1' });
    }
} assert.deepEqual(rt.violations, []); return { take: all.finish(), chunks }; }
const distance = (a: number[], b: number[]) => Math.hypot(...a.map((x, i) => x - b[i]));
for (const [early, reentry] of [[false, false], [true, false], [true, true]])
    test(`actual native wave cold join early=${early} reentry=${reentry}: socket prefix and delayed depiction`, async () => {
        // #11159: an arm is down half a second after its wave. The picture is a quarter of a second after the end, as the arm sinks, and
        // the last wave began before the first tick the socket still holds (depicted - 10).
        const whole = reentry ? 118 : early ? 106 : 150, shift = 5 - whole % 20, r = recording(early, reentry, shift), end = whole + shift, server = end + 35, depicted = server - 30, hot = (at: number) => r.chunks.filter(c => c.toTick <= at).slice(-12), socket = (at: number) => hot(at).filter(c => c.toTick > at - 40), selected = (at: number) => r.chunks.find(c => at >= c.fromTick && at < c.toTick)!;
        const full = new TakePeople(r.take);
        full.setTemplates([await template]);
        full.show(depicted * DT, depicted * DT);
        const own = selected(depicted), short = new TakePeople(own.take);
        short.setTemplates([await template]);
        short.setWaterHistory(socket(server).map(c => c.take));
        short.show((depicted - own.fromTick) * DT, depicted * DT);
        const before = Math.max(...full.bones(ID)[ID].arms.map((a, i) => distance(a.palm, short.bones(ID)[ID].arms[i].palm)));
        assert.ok(before > .0003, 'actual old socket prefix violates the existing0.3mm fresh-wave equivalence bound');
        let requests = 0, bytes = 0, release!: () => void;
        const pending = new Promise<void>(r => release = r), ctl = new AbortController(), history = new WorldMotionHistory(async (from, to, limit) => { requests++; await pending; const chunks = hot(server + 4).filter(c => c.toTick > from && c.fromTick < to).slice(0, limit); bytes = JSON.stringify({ chunks, next: null }).length; return chunks; }, ctl.signal), loading = history.start(socket(server), server, 30, 'world/epoch', () => 'world/epoch');
        assert.equal(history.start(socket(server), server, 30, 'world/epoch', () => 'world/epoch'), loading);
        assert.equal(history.loading, true);
        release();
        await loading;
        let after = 0, maxChunks = 0;
        for (let tick = depicted + 4; tick <= depicted + 270; tick += 5) {
            for (const fraction of [0, .25, .75]) {
                const t = tick + fraction, c = selected(t), prefix = history.history(socket(t + 30), c, t);
                assert.equal(history.enabled, true, 'bounded rolling history remains usable beyond12 seconds');
                maxChunks = Math.max(maxChunks, prefix.length);
                const fresh = new TakePeople(c.take);
                fresh.setTemplates([await template]);
                fresh.setWaterHistory(prefix.map(c => c.take));
                fresh.show((t - c.fromTick) * DT, t * DT);
                full.show(t * DT, t * DT);
                for (let i = 0; i < 2; i++)
                    after = Math.max(after, distance(full.bones(ID)[ID].arms[i].palm, fresh.bones(ID)[ID].arms[i].palm));
            }
        }
        console.log(JSON.stringify({ early, reentry, serverTick: server, depictedTick: depicted, socketFrom: socket(server)[0].fromTick, oldPrefixPalmDeltaM: before, supplementedPalmDeltaM: after, requests, responseBytes: bytes, maxChunks, delayedResponseTicks: 4, rollingTicks: 270 }));
        assert.ok(after < .0003, 'same existing0.3mm fresh-wave equivalence bound');
        assert.equal(requests, 1);
        assert.ok(maxChunks <= 14);
    });
test('a world the new engine runs never waits for its past, and nobody jumps for it (#10441)', async () => {
    for (const [early, reentry, opens] of [[false, false, 100], [false, false, 120], [false, false, 140], [true, false, 100], [true, true, 120]] as const) {
        const r = recording(early, reentry), ctl = new AbortController(), full = new TakePeople(r.take);
        full.setTemplates([await template]);
        // the page opens in the middle of the wave, the stream one chunk old: the picture comes with that chunk
        const live = (tick: number) => r.chunks.filter(c => c.fromTick >= opens && c.toTick <= tick + 40), h = new WorldMotionHistory(null, ctl.signal);
        assert.equal(h.loading, true, 'no chunk yet');
        void h.start(live(opens - 20), opens + 20, 30, 'same', () => 'same');
        assert.equal(h.loading, false, 'the first chunk is drawn at once');
        let people: TakePeople | null = null, own: (typeof r.chunks)[number] | null = null, was: number[][] | null = null, wasFull: number[][] | null = null, step = 0, stepFull = 0, apart = 0;
        for (let t = opens + 2; t < opens + 160; t += 1 / 3) {
            const c = r.chunks.find(x => x.fromTick <= t && t < x.toTick)!;
            if (!people) { people = new TakePeople(c.take); people.setTemplates([await template]); } else if (c !== own) people.setTake(c.take);
            own = c;
            people.setWaterHistory(h.history(live(t), c, t).map(x => x.take));
            people.show((t - c.fromTick) * DT, t * DT); full.show(t * DT, t * DT);
            const now = people.bones(ID)[ID].arms.map(a => [...a.palm]), nowFull = full.bones(ID)[ID].arms.map(a => [...a.palm]);
            now.forEach((p, i) => { if (was && wasFull) { step = Math.max(step, distance(p, was[i])); stepFull = Math.max(stepFull, distance(nowFull[i], wasFull[i])); } if (t > opens + 20) apart = Math.max(apart, distance(p, nowFull[i])); });
            was = now; wasFull = nowFull;
        }
        console.log(JSON.stringify({ early, reentry, opens, largestStepM: step, largestStepWithTheWholePastM: stepFull, apartAfterTheFirstChunkM: apart }));
        assert.ok(step < stepFull + .001, 'no hand moves further in a frame than with the whole past');
    }
    // a stream that holds the window is used as before
    const r = recording(), h = new WorldMotionHistory(null, new AbortController().signal);
    void h.start(r.chunks.slice(4, 10), 200, 30, 'same', () => 'same');
    assert.equal(h.enabled, true);
});
test('a page that started with less than the window hands on no more than the window once its stream holds more (#10441)', () => {
    // twenty Souls, each holding a thing, in the new engine's parts of half a second; the stream holds 24 of them, the window reaches over 10
    const Q = 2 ** 30, held = [{ observedAt: 0, entries: [{ id: 'cup', kind: 'fixture:cup@1', parent: 'native', slot: 7, pos: [0, 0, 0] as const, rot: [Q, 0, 0, 0] as const }] }];
    const bodies = Array.from({ length: 20 }, (_, i) => ({ entity: `person${i}`, soul: `soul${i}`, name: 'Person', heading: 0, samples: [{ at: 0, p: [i, 0, 0] as [number, number, number] }], held: [], heldEntries: held, look: { family: 'humanoid', nativeBody: 'native', nativeKindHash: 'ab'.repeat(32), nativeResources: [['souls:hand-left', 2, 7], ['souls:hand-right', 2, 4]] } }));
    const live = Array.from({ length: 24 }, (_, i) => chunkOf(bodies as never, 200 + i * 10, { rulesVersion: 'held-crowd', datetime: null }, 10) as unknown as Parameters<WorldMotionHistory['history']>[1]);
    const h = new WorldMotionHistory(null, new AbortController().signal);
    void h.start(live.slice(0, 3), 230, 30, 'same', () => 'same');
    assert.equal(h.enabled, false); assert.equal(h.loading, false);
    const own = live[21], tick = 415, given = h.history(live, own, tick);
    assert.deepEqual(given.map(c => c.fromTick), [330, 340, 350, 360, 370, 380, 390, 400, 410, 420]);
    const asked = (chunks: readonly { take: unknown }[]) => {
        const people = new TakePeople(own.take), inner = people as unknown as { heldSample(...a: unknown[]): unknown }, was = inner.heldSample.bind(people);
        let n = 0; inner.heldSample = (...a) => { n++; return was(...a); };
        try { people.setWaterHistory(chunks.map(c => c.take) as never); people.show((tick - own.fromTick) * DT, tick * DT); return n; } finally { people.dispose(); }
    };
    console.log(JSON.stringify({ chunksHeld: live.length, chunksGiven: given.length, pastPosesWithAll: asked(live), pastPosesWithTheWindow: asked(given) }));
    assert.ok(asked(given) < asked(live) / 2, 'fewer than half the past poses');
});
test('initial history settles owner/error/short/foreign/gap/conflict fallbacks without refetching', async () => {
    const r = recording(), live = r.chunks.filter(c => c.toTick <= 200 && c.toTick > 160), selected = r.chunks.find(c => c.fromTick === 160)!, ctl = new AbortController();
    let owner = 'old', finish!: (v: typeof live) => void;
    const changed = new WorldMotionHistory(() => new Promise(r => finish = r), ctl.signal), pending = changed.start(live, 200, 30, owner, () => owner);
    owner = 'new';
    finish(r.chunks.slice(4, 10));
    await pending;
    assert.equal(changed.loading, false);
    assert.equal(changed.enabled, false);
    for (const kind of ['error', 'short', 'foreign', 'gap', 'conflict']) {
        let count = 0;
        const fetched = structuredClone(r.chunks.slice(4, 10));
        if (kind === 'foreign')
            fetched[0].take.rulesVersion += 'foreign';
        if (kind === 'gap')
            fetched.splice(2, 1);
        if (kind === 'conflict')
            fetched.at(-1)!.take.finalStateHash = 'a'.repeat(64);
        const h = new WorldMotionHistory(async () => { count++; if (kind === 'error')
            throw Error('offline'); return kind === 'short' ? live : fetched; }, ctl.signal);
        await h.start(live, 200, 30, 'same', () => 'same');
        h.history(live, selected, 170);
        assert.equal(h.enabled, false, kind + ' cannot qualify a prefix');
        await h.start(live, 200, 30, 'same', () => 'same');
        assert.equal(count, 1);
    }
});
test('initial history abort/deadline settles and does not adopt a late owner response', async () => {
    const r = recording(), live = r.chunks.slice(8, 10);
    for (const deadline of [false, true]) {
        const ctl = new AbortController(), h = new WorldMotionHistory((_f, _t, _l, signal) => new Promise((_resolve, reject) => signal.addEventListener('abort', () => reject(Error('aborted')), { once: true })), ctl.signal, 4, 10), p = h.start(live, 200, 30, 'same', () => 'same');
        if (!deadline)
            ctl.abort();
        await p;
        assert.equal(h.enabled, false);
        if (deadline)
            assert.equal(h.loading, false);
    }
});
test('page arrival: a stream that already holds the window fetches nothing and draws the same prefix a fetch would', async () => {
    const r = recording(), live = r.chunks.slice(4, 10), selected = r.chunks.find(c => c.fromTick === 160)!, ctl = new AbortController();
    let count = 0;
    const own = new WorldMotionHistory(async () => { count++; return []; }, ctl.signal);
    await own.start(live, 200, 30, 'same', () => 'same');
    assert.equal(count, 0, 'no history request');
    assert.equal(own.loading, false);
    const fetched = new WorldMotionHistory(async (from, to) => r.chunks.filter(c => c.toTick > from && c.fromTick < to).slice(0, 12), ctl.signal);
    await fetched.start(r.chunks.slice(8, 10), 200, 30, 'same', () => 'same');
    const ids = (cs: { fromTick: number }[]) => cs.map(c => c.fromTick);
    assert.deepEqual(ids(own.history(live, selected, 170)), ids(fetched.history(live, selected, 170)));
    assert.equal(own.enabled, true);
    // a gap, or a second world base, in what the stream holds still asks for the window
    for (const broken of [[...live.slice(0, 2), ...live.slice(3)], live.map((c, i) => i ? c : { ...c, take: { ...c.take, finalState: { ...c.take.finalState, base: { other: true } } } })]) {
        let asked = 0;
        await new WorldMotionHistory(async () => { asked++; return []; }, ctl.signal).start(broken as typeof live, 200, 30, 'same', () => 'same');
        assert.equal(asked, 1);
    }
});
test('page arrival: a stream that catches up while the window is fetched ends the wait; the late answer is ignored', async () => {
    const r = recording(), selected = r.chunks.find(c => c.fromTick === 160)!, ctl = new AbortController();
    let aborted = false;
    const h = new WorldMotionHistory((_f, _t, _l, signal) => new Promise((_ok, no) => signal.addEventListener('abort', () => { aborted = true; no(Error('aborted')); }, { once: true })), ctl.signal);
    // the stream's first chunks are an older window (it is catching up): the window asked for is that one's
    const p = h.start(r.chunks.slice(5, 6), 120, 30, 'same', () => 'same');
    assert.equal(h.loading, true);
    assert.equal(h.start(r.chunks.slice(7, 10), 200, 30, 'same', () => 'same'), p, 'still short of the window of now: the same wait');
    assert.equal(h.loading, true);
    assert.equal(h.start(r.chunks.slice(4, 10), 200, 30, 'other', () => 'other'), p, 'another owner never ends this wait');
    assert.equal(h.loading, true);
    const live = r.chunks.slice(4, 10);
    void h.start(live, 200, 30, 'same', () => 'same');
    assert.equal(h.loading, false);
    assert.equal(aborted, true, 'the request is cancelled');
    await p;
    assert.deepEqual(h.history(live, selected, 170).map(c => c.fromTick), [80, 100, 120, 140, 160, 180]);
    assert.equal(h.enabled, true, 'the cancelled request does not turn it legacy');
});
