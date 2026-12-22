// Geometric observations of actual solids at committed poses in a fixed yard.
// Clip every 3D box to the occupied height, then project to the floor.
const cross=([x,y],[u,v],[a,b])=>(u-x)*(b-y)-(v-y)*(a-x)
const half=p=>{
 const h=[]
 for(const x of p){while(h.length>1 && cross(h.at(-2),h.at(-1),x)<=0)h.pop();h.push(x)}
 h.pop();return h
}
function distance(points,at){
 points.sort((a,b)=>a[0]-b[0]||a[1]-b[1])
 const hull=half(points).concat(half(points.reverse()))
 let best=Infinity,inside=hull.length>2
 for(let i=0;i<hull.length;i++){
  const a=hull[i],b=hull[(i+1)%hull.length]
  if(cross(a,b,at)<0)inside=false
  const x=at[0]-a[0],z=at[1]-a[1],u=b[0]-a[0],v=b[1]-a[1]
  const t=Math.max(0,Math.min(1,(x*u+z*v)/(u*u+v*v)||0))
  best=Math.min(best,Math.hypot(x-t*u,z-t*v))
 }
 return inside?0:best
}
export function projection(vertices,[x,y,z],height=1750000){
 const top=y+height
 if(vertices.every(p=>p[1]<=y)||vertices.every(p=>p[1]>=top))return Infinity
 const points=[]
 for(let i=0;i<8;i++){
  const a=vertices[i]
  if(a[1]>=y&&a[1]<=top)points.push([a[0],a[2]])
  for(const bit of [1,2,4]){
   if(i&bit)continue
   const b=vertices[i|bit]
   for(const h of [y,top]){
    if((a[1]-h)*(b[1]-h)>=0)continue
    const t=(h-a[1])/(b[1]-a[1])
    points.push([a[0]+(b[0]-a[0])*t,a[2]+(b[2]-a[2])*t])
   }
  }
 }
 return distance(points,[x,z])
}
