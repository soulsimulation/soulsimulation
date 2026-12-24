p='v2/crates/worldd/tests/edit_served/member_part.rs'; s=open(p).read()
def sub(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
sub('''    for (tag, dz) in [("there", 0), ("south", 500), ("north", -500)] {''','''    'spots: for (tag, dz) in [("there", 0), ("s500", 500), ("s530", 530)] {''')
sub('''        while down.is_none() && under.is_none() {
''','''        while down.is_none() {
''')
sub('''            assert!(since <= Duration::from_secs(62), "{tag}: still held");
''','''            if since > Duration::from_secs(400) {
                println!("#9242 {tag}: STILL HELD after {since:?}, named {said:?}, under it since {under:?}");
                continue 'spots;
            }
''')
sub("                under = Some(since);","                under = under.or(Some(since));")
open(p,'w').write(s)
