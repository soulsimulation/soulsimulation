p='crates/sim/src/walk/town.rs'
s=open(p).read()
a='''        const ABOUT: i64 = 4_000_000;
'''
assert s.count(a)==1
s=s.replace(a,a+'''        if self.ground == self.ground {
            return Vec::new();
        }
''')
open(p,'w').write(s)
