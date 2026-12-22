// Offline check of a retained staging yard. Does not open any page or world.
import {execFileSync} from 'node:child_process';
import {readFileSync,createReadStream} from 'node:fs';
import {join,resolve,sep} from 'node:path';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const dir=resolve(process.argv[2]||'.');
assert.ok(dir.includes(sep+'.local'+sep));
const json=p=>JSON.parse(readFileSync(join(dir,p),'utf8'));
const report=json('report.json'),setup=json('setup.json'),camera=json('film/observer.json');
const events=readFileSync(join(dir,'events.jsonl'),'utf8').trim().split('\n').map(JSON.parse);
const send=op=>events.filter(e=>e.type==='send'&&e.op===op);
assert.deepEqual([send('act').length,send('join').length,send('leave').length],[1,4,4]);
const actors=op=>[...new Set(send(op).map(x=>x.label))].sort();
assert.equal(actors('join').length,4);assert.deepEqual(actors('join'),actors('leave'));
assert.equal(setup.engineCommit,camera.revision);
assert.equal(setup.clientCommit,camera.clientRevision);
assert.ok(report.pass&&!report.interrupted&&camera.ok);
assert.deepEqual([report.placed,report.joints,report.left],[13,24,4]);
assert.ok(camera.ready>camera.start&&camera.ready<=send('act')[0].ms&&camera.stopAt>=send('leave').at(-1).ms);
assert.ok(send('join').every(x=>x.ms>=camera.ready&&x.ms<camera.stopAt));
const take=ext=>join(dir,'film','take.'+ext);
function readFrames(file){
  const v=JSON.parse(execFileSync('ffprobe',['-v','error','-show_entries','frame=best_effort_timestamp_time:stream=codec_type,width,height','-of','json',file],{maxBuffer:48<<20,timeout:180000}));
  assert.deepEqual(v.streams.map(s=>[s.codec_type,s.width,s.height]),[['video',1280,720]]);
  const ts=v.frames.map(f=>Number(f.best_effort_timestamp_time));
  assert.ok(ts.length>=2&&ts.every((t,i)=>Number.isFinite(t)&&(!i||t>=ts[i-1])));
  const gaps=ts.slice(1).map((t,i)=>Math.round((t-ts[i])*1000)).sort((a,b)=>a-b);
  const ms=Math.round((ts.at(-1)-ts[0])*1000);
  return {frames:ts.length,ms,meanFps:+((ts.length-1)*1000/ms).toFixed(2),p95Ms:gaps[Math.floor(.95*gaps.length)],maxGapMs:gaps.at(-1)};
}
const raw=readFrames(take('webm')),movie=readFrames(take('mp4'));
assert.equal(movie.frames,camera.frames);
assert.ok(raw.ms>=camera.stopAt-camera.ready&&movie.ms>=camera.stopAt-camera.ready);
const digest=createHash('sha256');
for await(const data of createReadStream(take('mp4')))digest.update(data);
console.log(JSON.stringify({engine:setup.engineCommit,client:setup.clientCommit,setupMs:camera.ready-events[0].ms,wallMs:camera.stopAt-camera.start,
  heldBlack:camera.heldBlack,raw,movie,clipSha256:digest.digest('hex')},null,2));
