// Read-only local diagnostic for the simulation world's own binary log.
// Sources: sim/src/log/record.rs, replica/src/encode.rs and effects.rs.
import assert from 'node:assert/strict'
const lut = new Uint32Array(256).map((_,ix)=>{
 let c=ix
 for(let bit=0;bit<8;bit++) c=(c>>>1) ^ ((c&1)?0x82f63b78:0)
 return c
})
export function crc(...parts) {
 let c=-1
 for(const bytes of parts)for(const b of bytes)c=lut[(c^b)&255]^(c>>>8)
 return (~c)>>>0
}
export function cbor(b) {
 let p=0
 function take(d=0){
  assert(d<=32 && p<b.length)
  let first=b[p++],type=first>>>5,n=first&31
  if(n===27) {let big=b.readBigUInt64BE(p);p+=8;n=big>BigInt(Number.MAX_SAFE_INTEGER)?big:Number(big)}
  else if(n>=24) {assert(n<27);let l=1<<(n-24);n=b.readUIntBE(p,l);p+=l}
  if(type===0)return n
  if(type===1)return typeof n==='bigint'? -1n-n:-1-n
  assert(Number.isSafeInteger(n) && n<=b.length-p)
  if(type===2||type===3){p+=n;return type===2?b.subarray(p-n,p):b.toString('utf8',p-n,p)}
  if(type===4)return Array.from({length:n},()=>take(d+1))
  assert.equal(type,5)
  let o={},last=-1
  for(let i=0;i<n;i++){const k=take(d+1);assert(k>last);last=k;o[k]=take(d+1)}
  return o
 }
 const v=take();assert.equal(p,b.length);return v
}
export function* records(buf,stats,input,progress={}){
 progress.code='header'
 progress.byte=0
 assert.equal(buf.toString('ascii',0,8),'souls-lg')
 assert.equal(buf.readUInt32LE(8),1)
 let salt=buf.subarray(28,32),prev=salt.readUInt32LE(),i=32
 assert.equal(prev,crc(buf.subarray(0,28)))
 Object.assign(stats,{records:0,parts:0,inputs:0,trailingBytes:0})
 while(i<buf.length) {
  Object.assign(progress,{byte:i,record:stats.records+1,code:'record-length'})
  if(i+12>buf.length || i+12+buf.readUInt32LE(i)>buf.length){stats.trailingBytes=buf.length-i;return}
  const n=buf.readUInt32LE(i),payload=buf.subarray(i+12,i+12+n)
  assert(n>0 && n<=67108864)
  progress.code='record-chain'
  assert.equal(prev,buf.readUInt32LE(i+4),'log chain')
  progress.code='record-checksum'
  prev=crc(salt,buf.subarray(i,i+8),payload)
  assert.equal(prev,buf.readUInt32LE(i+8),'log checksum')
  i+=12+n;stats.records++
  progress.code='input'
  if(payload[1]===0 && payload[2]===0x6b && payload.toString('ascii',3,14)==='souls:input'){stats.inputs++;input?.(cbor(payload));continue}
  progress.code='part'
  const part=cbor(payload)
  assert(Buffer.isBuffer(part[1]) && Array.isArray(part[2]))
  stats.parts++
  yield part
 }
}
