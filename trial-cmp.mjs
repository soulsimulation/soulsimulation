import { readFileSync } from 'node:fs';
const [a,b]=process.argv.slice(2).map(f=>JSON.parse(readFileSync(f)));
const nm=t=>t.name||t.id; const A=new Map(a.things.map(t=>[t.id,t])),B=new Map(b.things.map(t=>[t.id,t]));
const by=(l,k)=>Object.entries(l.reduce((m,x)=>{const y=k(x);m[y]=(m[y]||0)+1;return m},{})).sort((x,y)=>y[1]-x[1]);
const add=[...B.values()].filter(t=>!A.has(t.id)), rem=[...A.values()].filter(t=>!B.has(t.id));
console.log('added',add.length,JSON.stringify(by(add,t=>(t.entry||t.def)))); console.log(add.slice(0,130).map(t=>nm(t)+'<'+(nm(B.get(t.parent)||{})||'')).join(', '));
console.log('removed',rem.length,rem.map(nm).join(', '));
const both=[...B.values()].filter(t=>A.has(t.id)); const j=JSON.stringify;
for(const k of ['name','entry','parent','pose','world','ref','shape','scale_ppm','params']){const c=both.filter(t=>j(t[k])!==j(A.get(t.id)[k])); console.log('\n'+k,c.length, k==='params'?'':c.slice(0,k==='entry'||k==='ref'?0:70).map(t=>`${nm(t)}${k==='name'?' was '+A.get(t.id).name:''}`).join(', ')); if(k==='ref'||k==='entry')console.log(by(c,t=>A.get(t.id)[k]+' -> '+t[k]).slice(0,120).map(x=>x.join(' x')).join('; '));}
const keys=new Set([...a.things,...b.things].flatMap(Object.keys)); for(const k of keys){const n=both.filter(t=>j(t[k])!==j(A.get(t.id)[k])).length; if(n)console.log('field',k,n)}
for(const k of new Set([...Object.keys(a),...Object.keys(b)])) if(k!=='things') console.log('top',k,j(a[k])===j(b[k])?'same':'differs',Array.isArray(b[k])?`${a[k]?.length} -> ${b[k].length}`:'');
