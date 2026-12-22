// Read only the bounded, synthetic command index. No homes or raw client logs.
import assert from 'node:assert/strict';
export function examine(rows,activity){
  const actors=['Foreman','Ada','Bo','Cy','Di'];
  const builders=actors.slice(1);
  const sent=rows.filter(r=>r.type==='send');
  const pairs=rows.filter(r=>r.type==='paired');
  assert.deepEqual(pairs.map(p=>p.label),actors);
  assert.equal(new Set(pairs.map(p=>p.body)).size,5);
  assert.deepEqual(sent.map(s=>[s.label,s.op]),
    [['Foreman','act'],...builders.map(b=>[b,'join']),...builders.map(b=>[b,'leave'])]);
  assert(sent.slice(1).every(s=>s.activity===activity));
  const pending=new Map(),finals=new Map(),seen=new Map();
  let ready=false;
  for (const row of rows){
    const {type,label,op,sequence,outcome}=row;
    if(type==='ready'){assert(!ready);ready=true;}
    if(type==='send'){
      assert(ready && !pending.has(label));
      pending.set(label,op);
    }
    if(type!=='answer')continue;
    assert(Number.isSafeInteger(sequence));
    const key=label+'/'+sequence;
    assert(!finals.has(key));
    assert(pending.has(label));
    assert(!seen.has(label)||seen.get(label)===sequence);
    seen.set(label,sequence);
    if(outcome==='accepted')continue;
    assert(outcome==='receipt' || (outcome==='resolved' && row.completed));
    finals.set(key,{label,op:pending.get(label),sequence,outcome});
    pending.delete(label);
    seen.delete(label);
  }
  assert.equal(finals.size,9);
  assert.equal(pending.size,0);
  return [...finals.values()];
}
