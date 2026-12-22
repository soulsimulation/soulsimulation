// Integer pose arithmetic from replica/src/pose.rs. Decode already recorded
// rotations, never smooth the pivot nor fit an angle to the rendered frame.
export const q0=[1073741824,0,0,0]
const unit=1n<<30n, one=unit*unit
const abs=n=>n<0n?-n:n
const nearest=(a,b)=>a<0n?-((-a+b/2n)/b):(a+b/2n)/b
export function root(n){
 if(n<0n)throw RangeError()
 if(n<2n)return n
 let v=1n<<BigInt(Math.ceil(n.toString(2).length/2))
 for(;;){const w=(v+n/v)/2n;if(w>=v)return v;v=w}
}
const norm=q=>q.reduce((s,n)=>s+n*n,0n)
function gcd(a,b){while(b)[a,b]=[b,a%b];return a}
function canonical(q){
 const g=q.reduce((d,v)=>gcd(d,abs(v)),0n)
 if(!g)throw RangeError()
 const p=q.map(v=>v/(q.find(Boolean)<0n?-g:g)),s=norm(p)
 const k=root(one/s)
 const m=abs(k*k*s-one)<=abs((k+1n)**2n*s-one)?k:k+1n
 return p.map(v=>Number(m*v))
}
function normalized(q){
 const d=root(norm(q))
 return canonical(q.map(v=>nearest(v*unit,d)))
}
export function rot(q,v){
 if(q[0]===q0[0]&&!q[1]&&!q[2]&&!q[3])return v
 const [w,x,y,z]=q.map(BigInt),n=w*w+x*x+y*y+z*z,[a,b,c]=v.map(BigInt)
 const u=y*c-z*b,j=z*a-x*c,k=x*b-y*a
 return [nearest(n*a+2n*(w*u+y*k-z*j),n),nearest(n*b+2n*(w*j+z*u-x*k),n),nearest(n*c+2n*(w*k+x*j-y*u),n)].map(Number)
}
export function mul(q,r){
 if(q.every((x,i)=>x===q0[i]))return r
 if(r.every((x,i)=>x===q0[i]))return q
 const [w,x,y,z]=q.map(BigInt),[a,b,c,d]=r.map(BigInt)
 const product=[w*a-x*b-y*c-z*d,w*b+x*a+y*d-z*c,w*c-x*d+y*a+z*b,w*d+x*c-y*b+z*a]
 const scaled=product.map(n=>nearest(n,unit))
 return abs(norm(scaled)-one)<=1n<<32n?canonical(scaled):normalized(product)
}
export function yaw(m){
 if(!m)return q0
 const x=BigInt((m%360000+360000)%360000)*3622009729038561421n/360000n
 const x2=x*x/one
 let ts=x,tc=one,s=x,c=one
 for(let k=1n;ts||tc;k+=2n){
  tc=-(tc*x2/one)/(k*(k+1n))
  ts=-(ts*x2/one)/((k+1n)*(k+2n))
  s+=ts;c+=tc
 }
 return normalized([c,0n,s,0n])
}
