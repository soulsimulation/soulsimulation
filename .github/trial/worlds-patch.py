# TRIAL, never merged: what the lines' question costs, how many things roam, and bugbots among the stools.
import re
def sub(f,a,b):
    s=open(f).read(); assert s.count(a)==1,(f,a,s.count(a)); open(f,'w').write(s.replace(a,b))
L='v2/crates/worldd/src/lines.rs'
sub(L,'        let awake = self.kept.values().any(|k| k.awake(&|| standing(now))) || self.meet();\n','''        let t0 = std::time::Instant::now();
        let near = self.kept.values().any(|k| k.awake(&|| standing(now)));
        let t1 = std::time::Instant::now();
        let awake = near || self.meet();
        let legs: Vec<usize> = self.under_way().flat_map(|(_, u)| u.goings().map(|(g, _)| g.table.legs.len())).collect();
        eprintln!("TRIAL LINES near {near} in {} us, meet in {} us: awake {awake}, lines {}, legs {legs:?}", (t1 - t0).as_micros(), t1.elapsed().as_micros(), self.kept.len());
''')
A='v2/crates/worldd/src/answers.rs'
sub(A,'''            .tick(tree, b, &entries, loads, &self.effects, now);
        if !out.is_empty() {
''','''            .tick(tree, b, &entries, loads, &self.effects, now);
        static WROTE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let wrote = WROTE.fetch_add(out.len(), std::sync::atomic::Ordering::Relaxed) + out.len();
        if self.tick % 100 == 0 {
            eprintln!("TRIAL ROAM {} things, {}, {wrote} records so far", self.roaming.len(), self.roaming.trial(now));
        }
        if !out.is_empty() {
''')
F='v2/tools/bench/act-cost/facts.mjs'
sub(F,"if (chosen.length < many) throw new Error(`only ${chosen.length} clear spots for ${many} stools`);","console.log(`${found.length} clear spots of ${many} asked`); if (found.length < 40) throw new Error(`only ${found.length} clear spots`);")
sub(F,"const most = [0, 20, 60, 150].find((n) => flat(n).length >= many), chosen = flat(most ?? 150);\n","""const most = [0, 20, 60, 150].find((n) => flat(n).length >= many), found = flat(most ?? 150);
const bots = Number(opt('bots', 0)), room = Number(opt('room', 0));
const chosen = room ? found.filter((_, k) => k % 2 === 0).slice(0, many / 2) : found;
if (bots) {
  facts.kinds.push({ ref: 'act-bugbot@1', hash: 'c3'.repeat(32), name: 'eden:bugbot', form: 'point' });
  found.filter((_, k) => k % 2 === 1).slice(0, bots).forEach(([x, z], k) => {
    const at = [x, level(x, z, most), z, 0], id = `act-bugbot-${k}`;
    facts.things.push({ id, def: 'act-bugbot@1', ref: 'act-bugbot@1', parent: null, pose: at, world: at, scale_ppm: 1_000_000, name: id, entry: 'eden:bugbot', solids: [] });
  });
  console.log(`bugbots: ${facts.things.filter((t) => t.entry === 'eden:bugbot').length}`);
}
""")

sub('v2/crates/worldd/src/roam.rs',"""    pub fn tick(
        &mut self,
        tree: &Tree,
        b: &mut Bodies,
""","""    pub fn trial(&self, now: Micros) -> String {
        static WAS: std::sync::Mutex<BTreeMap<Id, String>> = std::sync::Mutex::new(BTreeMap::new());
        let walks = self.things.values().filter(|t| t.moved.as_ref().is_some_and(|m| m.roam.walk().places.len() > 1)).count();
        let is: BTreeMap<Id, String> = self.things.iter().filter_map(|(id, t)| Some((*id, format!("{:?}", t.moved.as_ref()?.at(now))))).collect();
        let was = std::mem::replace(&mut *WAS.lock().unwrap(), is.clone());
        let went = is.iter().filter(|(id, at)| was.get(id).is_some_and(|w| w != *at)).count();
        format!("{walks} with a walk, {went} elsewhere than 5 s before")
    }

    pub fn tick(
        &mut self,
        tree: &Tree,
        b: &mut Bodies,
""")
