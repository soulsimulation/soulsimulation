import subprocess, re
T='crates/worldd/src/turning.rs'; D='crates/supervisor/src/deploy.rs'; L='crates/supervisor/src/tiles.rs'
served=lambda t: ['cargo','test','--locked','-p','worldd','--test','edit_served',t,'--','--nocapture']
unit=lambda t: ['cargo','test','--locked','-p','supervisor','--lib',t]
now='{ self.now(%s, State::Turned, own); return None; }'
M=[
 ('must: turned said before its checkpoint', T, 'return self.confirm(step);', now%'step', [served('i10197_a_turn_back_is_said_only')]),
 ('must, folder without its step', T, 'true => self.confirm(turned(Form::OnePiece)),', 'true => '+now%'turned(Form::OnePiece)'+',', [served('i10197_a_turn_back_is_said_only')]),
 ('should: the start is not ended first', L, 'if let Err(e) = unit.stop() {', 'if let Err(e) = Ok::<(), String>(()) {', [unit('a_start_given_up')]),
 ('should: asked by hand beside a copy', T, '        if into == Form::Blocks {\n            tiles::no_copy(&dir)?;\n        }\n', '', [served('i10197_a_turned_world_is_turned_back'), served('i10197_a_turn_that_cannot_be_done')]),
 ('no rollback to a build that knows no turned world', D, 'if !turned {\n        new.kept_writes.remove(TURNED);\n    }', 'new.kept_writes.remove(TURNED);', [unit('deploy::')]),
 ('deploy tiles does not wait for the start', L, 'let first = taken_up(&state, self.canary.start_within, &mut || unit.exited())\n            .and_then(|()|', 'let first = Ok::<(), String>(())\n            .and_then(|()|', [unit('tiles::')]),
]
def run(c):
    r=subprocess.run(c,capture_output=True,text=True); o=r.stdout+r.stderr
    if 'could not compile' in o: return 'DID NOT COMPILE '+o[-1500:]
    m=re.findall(r'test result: (\S+) (\d+) passed; (\d+) failed',o)
    p=re.findall(r"panicked at [^\n]*\n[^\n]*",o)
    return ('green' if r.returncode==0 else 'RED')+f' {m} '+' | '.join(x.replace('\n',' ')[:260] for x in p[:2])
for name,f,a,b,cs in M:
    s=open(f).read(); assert s.count(a)==1,(name,s.count(a))
for name,f,a,b,cs in M:
    s=open(f).read()
    for c in cs: print('MUTANT',name,'| as it is |',run(c),flush=True)
    open(f,'w').write(s.replace(a,b))
    for c in cs: print('MUTANT',name,'| without it |',run(c),flush=True)
    open(f,'w').write(s)
