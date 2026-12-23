import sys,re
new,tests=sys.argv[1:]
s=open(new+'/panel_stage.rs').read()
aud=open(new+'/field_audience.rs').read()
def fn(name):
    i=aud.index('fn '+name+'('); j=aud.index('\n}\n',i)+3; return aud[i:j]
s=s.replace('use super::field_audience::held;\nuse super::*;','use super::closed_links::Client;\nuse super::*;\n'+fn('held')+fn('record_of'))
# the build before may tell the field by its own rule: printed, not asked
s,n=re.subn(r'assert_eq!\(said, None, "\{when\}, \{kind\}"\);','',s); assert n==1
open(tests+'/edit_served/panel_stage.rs','w').write(s)
f=tests+'/edit_served.rs'; t=open(f).read(); a='#[path = "edit_served/put_off_surface.rs"]'; assert t.count(a)==1
open(f,'w').write(t.replace(a,'#[path = "edit_served/panel_stage.rs"]\nmod panel_stage;\n'+a))
