# gives the made-up Souls of the engine's test tools a name: the next client asks for one before a Soul's first act (soul#571). argv[1]: a checkout.
import os, sys
root = sys.argv[1]; live = not os.path.exists(os.path.join(root, 'content/kinds/creatures/bugbot.json'))   # 0.197's tree: the seat only
def sub(f, a, b, n):
    p = os.path.join(root, f); s = open(p).read(); assert s.count(a) == n, (f, a, s.count(a)); open(p, 'w').write(s.replace(a, b))
sub('tools/playtest/arena/new-engine/seat.mjs', "...pairArgs(world, label)], {", "...pairArgs(world, label), '--name', name ?? label], {", 1)
if not live:
    V = 'v2/client/served/'
    sub(V + 'calendar.test.mjs', "'--label', label], null", "'--label', label, '--name', `Wren ${label}`], null", 1)
    sub(V + 'climb.test.mjs', "{ worlds: { local: { gateway, directory: origin } } }", "{ worlds: { local: { gateway, directory: origin } }, souls: Object.fromEntries(souls.map((s, k) => [s.soul, { name: `Wren ${k + 1}`, world: 'local' }])) }", 1)
    for f in ('ground-walk', 'speech'):
        for g in ('gateway', 'gateway:s.observer.gateway'):
            sub(V + f + '.test.mjs', "{worlds:{local:{%s,directory:origin}}}" % g, "{worlds:{local:{%s,directory:origin}},souls:Object.fromEntries(seats.map((s,k)=>[s.soul,{name:`Wren ${k+1}`,world:'local'}]))}" % g, 1)
    sub('tools/release/first-day/agent.mjs', "'--label', 'claude', '--advert', advert]", "'--label', 'claude', '--name', process.env.NAME || 'Wren', '--advert', advert]", 1)
    sub('v2/tools/dev/copy.mjs', "await pair(dir, base, 'pair', world);", "await pair(dir, base, 'pair', world, '--name', 'Wren');", 1)
    sub('v2/tools/dev/copy.smoke.mjs', "say('pair', c.world).code", "say('pair', c.world, '--name', `Wren ${k + 1}`).code", 1)
