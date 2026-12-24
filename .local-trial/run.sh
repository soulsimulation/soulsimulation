set -uo pipefail
# Only to read: four bodies of the wider class, each member's walks to its places as the engine gives them, past the 90 s.
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
cat > $RUNNER_TEMP/p.py <<'P'
import sys
def edit(p,subs):
    s=open(p).read()
    for a,b in subs:
        assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
    open(p,'w').write(s)
T='v2/crates/worldd/tests/edit_served/member_bay.rs'; B='v2/crates/worldd/src/bodies.rs'
if sys.argv[1]=='log':
    edit(T,[('Some(["usual", "wide-floater", "wide", "wide-floater"])','Some(["wide", "wide", "wide", "wide"])'),
('''                                panic!(
                                    "{} us before {remaining}''','''                                eprintln!(
                                    "{} us before {remaining}'''),
('''        assert!(
            world_since(&w, progress) < Duration::from_secs(90),
''','''        if placed.len() >= 8 {
            let t = copy.tree();
            let mut row = format!("{:?} since the last part:", world_since(&w, progress));
            for m in &ms {
                let p = t.node(t.handle(m.body).unwrap()).unwrap().place().unwrap().position;
                row += &format!(" {:?} ({}, {});", m.body, p.x / 1000, p.z / 1000);
            }
            for id in children.keys().filter(|id| t.handle(**id).is_some()) {
                row += &format!(" crew {id:?} for {:?};", children[id]);
            }
            eprintln!("{row}");
        }
        assert!(
            world_since(&w, progress) < Duration::from_secs(300),
''')])
    edit(B,[('''        let (activity, body) = key;
        let started = by''','''        let (activity, body) = key;
        l21(format!(
            "{} walk {body:?} from {:?} to {to:?}",
            self.runner.now,
            self.runner.controller.body(body).map(|m| m.pose.position)
        ));
        let started = by'''),
('''                    for key in off {
                        self.places_off.remove(&key);
                        out.off.push(key);
''','''                    for key in off {
                        l21(format!("{now} given up {:?}", key.1));
                        self.places_off.remove(&key);
                        out.off.push(key);
'''),
('''            self.places_again.insert(activity, (off.len(), idle, now));
            for key in off {
''','''            self.places_again.insert(activity, (off.len(), idle, now));
            l21(format!("{now} again {idle}: {:?}", off.iter().map(|k| k.1).collect::<Vec<_>>()));
            for key in off {
'''),
('''/// Horizontal distance in µm for both taking and vacating a place.
''','''fn l21(line: String) {
    use std::io::Write;
    if let Some(path) = std::env::var_os("L21_LOG")
        && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path)
    {
        let _ = writeln!(f, "{line}");
    }
}

/// Horizontal distance in µm for both taking and vacating a place.
''')])
else:
    # A possible mend: of two who stand in each other's way, one goes and the other stands; each time the other one.
    edit(B,[('''            for key in off {
                if let Some(&(_, _, _, node, to, _)) = todo.iter().find(|t| (t.0, t.1) == key) {
''','''            let mut off = off;
            if idle % 2 == 1 {
                off.reverse();
            }
            let mut sent: Vec<Id> = Vec::new();
            for key in off {
                let c = &self.runner.controller;
                let of = |b: Id| c.build(b).map_or(Size::Standard, |x| x.size);
                let close = |b: &Id| {
                    let Some((p, q)) = c.body(*b).zip(c.body(key.1)) else {
                        return false;
                    };
                    place_gap(p.pose.position, q.pose.position)
                        <= i128::from((of(*b).apart_mm(of(key.1)) + 140) * 1000)
                };
                if sent.iter().any(close) {
                    continue;
                }
                sent.push(key.1);
                if let Some(&(_, _, _, node, to, _)) = todo.iter().find(|t| (t.0, t.1) == key) {
''')])
P
go() { rm -f $RUNNER_TEMP/steps.txt; (cd v2 && cargo test -p worldd --test edit_served --locked --no-run 2>&1 | grep -vE "$q" | tail -30; L21_LOG=$RUNNER_TEMP/steps.txt timeout 500 cargo test -p worldd --test edit_served --locked -- member_bay::a_crew_of_the_bodies_visitors_wear_fills_every_place --exact --ignored --nocapture > $RUNNER_TEMP/o 2>&1; echo "$1 exit $?")
  clean() { sed -E 's/Id \{ scope: Scope\(\[[^]]*\]\), counter: ([0-9]+) \}/#\1/g; s/Scope\(\[[^]]*\]\)/S/g' "$1" | cut -c1-420; }
  clean $RUNNER_TEMP/o | grep -v "since the last part" | tail -45; echo "== $1 walks"; clean $RUNNER_TEMP/steps.txt | awk '$1 > 100000000' | head -90; echo "== $1 rows"; clean $RUNNER_TEMP/o | grep "since the last part" | awk 'NR%20==1' | head -70; }
python3 $RUNNER_TEMP/p.py log || { echo "all exit 1"; exit 1; }
go AS-IT-IS
python3 $RUNNER_TEMP/p.py mend || { echo "all exit 1"; exit 1; }
go ONE-GOES
echo "all exit 0"
