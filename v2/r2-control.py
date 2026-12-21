p='crates/sim/src/controller/mod.rs'
s=open(p).read()
a='''        let room = if s.beside >= SQUEEZE_AFTER {
            SQUEEZE
'''
assert s.count(a)==1
s=s.replace(a,'''        let room = if s.beside >= SQUEEZE_AFTER {
            0
''')
open(p,'w').write(s)
