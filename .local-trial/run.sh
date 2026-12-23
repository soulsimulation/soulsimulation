set -uo pipefail
# Only to read why four bodies of the wider class stop after the eighth part: what is printed, nothing is judged.
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
python3 - <<'P'
p='v2/crates/worldd/tests/edit_served/member_bay.rs'
s=open(p).read()
def sub(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
sub('Some(["usual", "wide-floater", "wide", "wide-floater"])','Some(["wide", "wide", "wide", "wide"])')
sub('''                            last = format!("{:?} {:?} by {:?}", f[&3], f[&4], m.body);
''','''                            last = format!("{:?} {:?} by {:?}", f[&3], f[&4], m.body);
                            if placed.len() >= 7 {
                                eprintln!("{} us step {last}", env.at);
                            }
''')
sub('''                                panic!(
                                    "{} us before {remaining}''','''                                eprintln!(
                                    "{} us before {remaining}''')
sub('''                            let crew = replica::activity::Node::from_fields(fields).unwrap();
''','''                            let crew = replica::activity::Node::from_fields(fields).unwrap();
                            if placed.len() >= 7 {
                                eprintln!("{} us crew for {slot} of {id:?}: {:?}", env.at, crew.members.iter().map(|m| m.body).collect::<Vec<_>>());
                            }
''')
sub('''        assert!(
            world_since(&w, progress) < Duration::from_secs(90),
''','''        if placed.len() >= 8 {
            let t = copy.tree();
            let mut row = format!("{:?} since the last part:", world_since(&w, progress));
            for m in &ms {
                let b = t.node(t.handle(m.body).unwrap()).unwrap();
                let p = b.place().unwrap().position;
                row += &format!(" {:?} ({}, {}) {:?};", m.body, p.x / 1000, p.z / 1000, b.moved().map(|m| m.linear));
            }
            for id in children.keys().filter(|id| t.handle(**id).is_some()) {
                let n = t.node(t.handle(*id).unwrap()).unwrap();
                let c = replica::activity::Node::from_fields(n.fields()).unwrap();
                row += &format!(" child {id:?} for {:?} of {:?};", children[id], c.members.iter().map(|m| m.body).collect::<Vec<_>>());
            }
            eprintln!("{row}");
        }
        assert!(
            world_since(&w, progress) < Duration::from_secs(90),
''')
open(p,'w').write(s)
P
[ $? = 0 ] || { echo "all exit 1"; exit 1; }
cd v2; cargo test -p worldd --test edit_served --locked --no-run 2>&1 | grep -vE "$q" | tail -40
timeout 400 cargo test -p worldd --test edit_served --locked -- member_bay::a_crew_of_the_bodies_visitors_wear_fills_every_place --exact --ignored --nocapture > $RUNNER_TEMP/o 2>&1; echo "why exit $?"
sed -E 's/Id \{ scope: Scope\(\[[^]]*\]\), counter: ([0-9]+) \}/#\1/g; s/Scope\(\[[^]]*\]\)/S/g' $RUNNER_TEMP/o | cut -c1-700 > $RUNNER_TEMP/p; grep -v "since the last part" $RUNNER_TEMP/p | tail -90; echo ROWS; grep "since the last part" $RUNNER_TEMP/p | awk 'NR%3==1' | head -150
echo "all exit 0"
