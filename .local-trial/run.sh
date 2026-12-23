set -uo pipefail
# Only to read why the crew turns back: the test's own stops are printed instead, with where everybody stands.
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
python3 - <<'P'
p='v2/crates/worldd/tests/edit_served/member_bay.rs'
s=open(p).read()
def sub(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
sub('''                                panic!(
                                    "{} us before {remaining}''','''                                eprintln!(
                                    "{} us before {remaining}''')
sub('''                                    panic!("{} us {last} reversed, {placed:?}", env.at)
''','''                                    eprintln!("{} us {last} reversed", env.at);
                                    for m in &ms {
                                        let b = t.node(t.handle(m.body).unwrap()).unwrap();
                                        let p = b.place().unwrap();
                                        eprintln!("  {:?} at {:?}, {:?}", m.body, p.position, p.support);
                                    }
                                    let l = t.node(t.handle(h.load).unwrap()).unwrap();
                                    eprintln!("  load {:?} in {:?} at {:?}", h.load, l.parent(), l.place());
                                    for g in &h.holds {
                                        eprintln!("  hold {:?} {:?}", g.body, g.grip);
                                    }
''')
sub('''                            let crew = replica::activity::Node::from_fields(fields).unwrap();
''','''                            let crew = replica::activity::Node::from_fields(fields).unwrap();
                            eprintln!("{} us crew for {slot} of {id:?}: {:?}", env.at, crew.members.iter().map(|m| (m.body, t.node(t.handle(m.body).unwrap()).unwrap().place().unwrap().position)).collect::<Vec<_>>());
''')
open(p,'w').write(s)
P
[ $? = 0 ] || { echo "all exit 1"; exit 1; }
cd v2; cargo test -p worldd --test edit_served --locked --no-run 2>&1 | grep -vE "$q" | tail -40
timeout 400 cargo test -p worldd --test edit_served --locked -- member_bay::a_crew_of_the_bodies_visitors_wear_fills_every_place --exact --ignored --nocapture > $RUNNER_TEMP/o 2>&1; echo "why exit $?"
sed -E 's/Id \{ scope: Scope\(\[[^]]*\]\), counter: ([0-9]+) \}/#\1/g; s/Scope\(\[[^]]*\]\)/S/g' $RUNNER_TEMP/o | cut -c1-900 | awk '!s[$0]++' | head -220
echo "all exit 0"
