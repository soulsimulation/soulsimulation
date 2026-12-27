# worse.py: each worse version of the mend must turn the store's test red. Run in v2.
import subprocess,sys
p='crates/gatewayd/src/inbox_store.rs'; good=open(p).read()
V=[('what they say is not asked','*id == own && said.is_none_or(|said| said == says)','*id == own'),
 ('its id is as long as its parts','format!("i_{}", to_hex(&sha256(of.as_bytes())))','of'),
 ('it keeps the other one\'s id','                apart(&own, says)\n','                item.id.clone()\n'),
 ('what they said is not read back','seen.2 = u64::try_from(*n).ok();','let _ = (&seen, n);'),
 ('one noted by an older gateway is another','said.is_none_or(|said| said == says)','said.is_some_and(|said| said == says)')]
bad=0
def run():
    r=subprocess.run('cargo test -p gatewayd --locked --lib i11282'.split(),capture_output=True,text=True); return r.returncode,r.stdout+r.stderr
c,o=run(); print('AS IT IS:','green' if c==0 and ' 1 passed' in o else 'NOT GREEN\n'+o[-3000:]); bad+=not(c==0 and ' 1 passed' in o)
for n,a,b in V:
    assert good.count(a)==1,(n,good.count(a)); open(p,'w').write(good.replace(a,b)); c,o=run()
    red='test result: FAILED' in o; bad+=not red
    print('WORSE',n+':','red, as it must be. '+' '.join([l for l in o.splitlines() if 'panicked' in l or 'left:' in l or 'right:' in l][:3]) if red else 'NOT RED\n'+o[-2500:])
open(p,'w').write(good); sys.exit(bad>0)
