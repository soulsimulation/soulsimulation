p='crates/worldd/src/places.rs'
s=open(p).read()
a='''room: bool) -> bool {
    let grow = body_half();
'''
assert s.count(a)==1
s=s.replace(a,'''room: bool) -> bool {
    if room && !reaches_thing(p, slot, (own, near), false) {
        return false;
    }
    let grow = body_half();
''')
open(p,'w').write(s)
