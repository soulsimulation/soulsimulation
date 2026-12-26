# Trial only: the list the opening takes is told, and ?old takes it as before the change.
def sub(p, a, b):
    s = open(p).read(); assert s.count(a) == 1, (p, a); open(p, 'w').write(s.replace(a, b))
sub('apps/web/src/v2-engine/moment-link.ts', '=> past || !history || !linkOpening.awaitsPast;', '=> !!(globalThis as { __old458?: boolean }).__old458 || past || !history || !linkOpening.awaitsPast;')
a = "initialBodyIds=Object.keys(initialEntities).filter(id=>initialRecords[id]?.kind==='human');"
sub('apps/web/src/LiveWorld.tsx', a, a + "((globalThis as {__openings?:unknown[]}).__openings??=[]).push({at:Math.round(performance.now()),past:!!past.current,ids:[...Object.keys(initialEntities).filter(id=>initialRecords[id]?.kind==='human'),...floaterIds]});")
sub('apps/web/src/LiveWorld.tsx', "          shown.current = { tick: depictedTick, datetime, take, entities: sampled.entities };\n", "          shown.current = { tick: depictedTick, datetime, take, entities: sampled.entities };(globalThis as {__shownTick?:number}).__shownTick=depictedTick;\n")
sub('apps/web/src/LiveWorld.tsx', "        try {\n          if(people instanceof WorldLightPeople&&peopleKit){", "        try {\n          if(past.current&&(globalThis as {__breakPast?:boolean}).__breakPast)throw Error('trial: a past that cannot be drawn');\n          if(people instanceof WorldLightPeople&&peopleKit){")
