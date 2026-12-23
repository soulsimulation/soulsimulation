import re,sys
s=open('apps/web/src/v2-engine/takes-carry-facing.test.ts').read()
mine='drawnTo' in s
s=s.replace("[1, 4, 7, 8, 9, 10]","[1,2,3,4,5,6,7,8,9,10]").replace("[undefined, 0, 30, 60, 90]","[undefined,0,10,20,30,40,50,60,70,80,90]").replace("[40, 90, -90, 135, 179, -120, -179]","[90,120,135,150,165,179,-179]")
a="      const apart = (a: number, b: number) => Math.abs(((a - b)"
assert s.count(a)==1
i=s.index(a); j=s.index("\n",i)+1
if not mine:
    b="sampleTake(take, k * TICK_US / 1e6).entities.v2_c_1.yaw]);\n      }\n"
    k=s.index(b); k2=k+b.index("\n")+1
    s=s[:k2]+"        ends.push([(from + 10) * TICK_US, sampleTake(take, .5).entities.v2_c_1.yaw]);\n"+s[k2:]
    s=s.replace("const yaws: [number, number][] = [];\n      for (let from = FROM; from < FROM + 130","const yaws: [number, number][] = [], ends: [number, number][] = [];\n      for (let from = FROM; from < FROM + 130",1)
    i=s.index(a); j=s.index("\n",i)+1
s=s[:j]+"""      const step = Math.max(...yaws.slice(1).map((y, i) => apart(y[1], yaws[i][1]))) * 180 / Math.PI, seam = Math.max(...ends.slice(0, -1).map(([t, y]) => apart(y, yaws.find(([at]) => at === t)![1]))) * 180 / Math.PI;
      console.log('MOST', again ? 'again' : 'first', quiet === undefined ? 'busy' : 'still', wide, step.toFixed(1), seam.toFixed(1));
      return;
"""+s[j:]
open('apps/web/src/v2-engine/zz-most.test.ts','w').write(s)
