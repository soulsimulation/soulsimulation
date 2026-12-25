
impl Place {
    /// The most its process has held and what it holds now, MB.
    fn held(&self) -> String {
        let pid = std::fs::read_to_string(self.base.join("unit/pid")).unwrap_or_default();
        let said = std::fs::read_to_string(format!("/proc/{}/status", pid.trim())).unwrap_or_default();
        let of = |k: &str| {
            let l = said.lines().find(|l| l.starts_with(k)).unwrap_or("");
            l.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024
        };
        format!("most {} now {}", of("VmHWM"), of("RssAnon"))
    }

    fn tiles_now(&self) -> usize {
        self.ground(&self.state()).0
    }

    /// An edit that is answered, or `None` when its connection broke.
    fn tried(&self, g: &mut God, asked: &Asked) -> Option<Said> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.edit(g, asked))).ok()
    }

    /// The world died: started again as its machine would, and what stands and what is gone.
    fn after_its_end(&mut self, what: &str, tiles_before: usize) {
        let t0 = Instant::now();
        let status = self.base.join("unit/status");
        while !status.exists() && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(20));
        }
        println!("STEP DIED at {what}: exit {:?}", std::fs::read_to_string(&status).unwrap_or_default().trim());
        let t0 = Instant::now();
        let ok = self.switched(Place::restart);
        println!("STEP back: {ok}, every Soul connected after {:?}", t0.elapsed());
        let lost = self.lost.borrow().clone();
        println!("STEP tiles before that edit {tiles_before}, now {}; records lost {lost:?}", self.tiles_now());
        std::thread::sleep(Duration::from_secs(20));
        println!("STEP started after its end: {}", self.held());
        let mut g = self.god();
        let got = self.tried(&mut g, &Asked::Undo);
        println!("STEP undo asked again: {got:?}");
    }
}

/// Land laid sixty tiles an edit up to the most a ground in one piece may be, then every edit undone.
#[test]
#[ignore = "a trial's"]
fn a_ground_that_grew_is_taken_back() {
    let tag = "r";
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    let mut p = Place::new(tag, &library, &things, 12, &[]);
    p.has_a_creator();
    p.switched(Place::restart);
    if std::env::var_os("THERE_FORWARD").is_some() {
        println!("STEP moved to the new build: {}", p.forward());
    }
    let pause = std::env::var("PAUSE_S").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    std::thread::sleep(Duration::from_secs(20));
    println!("STEP started: {}", p.held());
    let half = side_of(p.tag()) / 2;
    let mut all = Vec::new();
    for tx in half..half + 60 {
        for tz in -half..half {
            all.push(tile(tx, tz, 0));
        }
    }
    let mut g = p.god();
    let mut taken = 0;
    let mut tiles = p.tiles_now();
    for rows in all.chunks(60) {
        let Some(got) = p.tried(&mut g, &p.land(rows.to_vec())) else {
            p.after_its_end(&format!("laying {}", taken + 1), tiles);
            return;
        };
        println!("STEP laid {}: kind {}, {}", taken + 1, got.kind, p.held());
        if got.kind != 1 {
            break;
        }
        taken += 1;
        p.keep();
        tiles = p.tiles_now();
        std::thread::sleep(Duration::from_secs(pause));
    }
    for n in 1..=taken {
        let Some(got) = p.tried(&mut g, &Asked::Undo) else {
            p.after_its_end(&format!("undoing {n} of {taken}"), tiles);
            return;
        };
        println!("STEP undone {n}: kind {}, {}", got.kind, p.held());
        if got.kind != 1 {
            break;
        }
        p.keep();
        tiles = p.tiles_now();
        std::thread::sleep(Duration::from_secs(pause));
    }
    std::thread::sleep(Duration::from_secs(15));
    println!("STEP still serving: {}, {tiles} tiles", p.held());
    drop(g);
    let t0 = Instant::now();
    p.switched(Place::restart);
    println!("STEP started again: every Soul connected after {:?}", t0.elapsed());
    std::thread::sleep(Duration::from_secs(20));
    println!("STEP started again: {}", p.held());
}

/// One tile of the land changed at a time, as by hand: `DIGS` edits, `PAUSE_S` apart; then as many undone, as fast.
#[test]
#[ignore = "a trial's"]
fn land_is_changed_by_hand() {
    let tag = "r";
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    let mut p = Place::new(tag, &library, &things, 12, &[]);
    p.has_a_creator();
    p.switched(Place::restart);
    if std::env::var_os("THERE_FORWARD").is_some() {
        println!("STEP moved to the new build: {}", p.forward());
    }
    let of = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(1);
    let (digs, pause) = (of("DIGS"), of("PAUSE_S"));
    std::thread::sleep(Duration::from_secs(20));
    println!("STEP started: {}, {} tiles", p.held(), p.tiles_now());
    let mut g = p.god();
    let far = side_of(p.tag()) / 2 - 1;
    for n in 1..=digs {
        let i = i64::try_from(n).unwrap();
        let t = Instant::now();
        let Some(got) = p.tried(&mut g, &p.land(vec![tile(far - i % 8, far - i / 8, 300 + i)])) else {
            p.after_its_end(&format!("dig {n}"), 0);
            return;
        };
        if n % 4 == 0 || got.kind != 1 {
            println!("STEP dug {n}: kind {}, {}", got.kind, p.held());
        }
        std::thread::sleep(Duration::from_secs(pause).saturating_sub(t.elapsed()));
    }
    for n in 1..=digs {
        let t = Instant::now();
        let Some(got) = p.tried(&mut g, &Asked::Undo) else {
            p.after_its_end(&format!("undo {n} of {digs}"), 0);
            return;
        };
        if n % 4 == 0 || got.kind != 1 {
            println!("STEP undone {n}: kind {}, {}", got.kind, p.held());
        }
        std::thread::sleep(Duration::from_secs(pause).saturating_sub(t.elapsed()));
    }
    std::thread::sleep(Duration::from_secs(15));
    println!("STEP still serving: {}, log {} bytes", p.held(), p.log_bytes());
}

/// Land laid `LAYS` times, sixty new tiles each, `UNDOS` of them undone, `PAUSE_S` apart; `WAIT_S` later the world is
/// stopped and started, and started again as often as it dies, five times at most. Each process: the most it held.
#[test]
#[ignore = "a trial's"]
fn land_extended_and_started_again() {
    let tag = "r";
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    let mut p = Place::new(tag, &library, &things, 12, &[]);
    p.has_a_creator();
    p.switched(Place::restart);
    if std::env::var_os("THERE_FORWARD").is_some() {
        println!("STEP moved to the new build: {}", p.forward());
    }
    let of = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(u32, u64, f64, Instant)>::new()));
    let (into, unit) = (seen.clone(), p.base.join("unit"));
    std::thread::spawn(move || {
        loop {
            let pid = std::fs::read_to_string(unit.join("pid")).unwrap_or_default();
            if let Ok(pid) = pid.trim().parse::<u32>() {
                let said = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
                let l = said.lines().find(|l| l.starts_with("RssAnon")).unwrap_or("");
                let mb = l.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024;
                let mut all = into.lock().unwrap();
                if all.last().is_none_or(|s| s.0 != pid) {
                    all.push((pid, 0, 0.0, Instant::now()));
                }
                let s = all.last_mut().unwrap();
                if mb > s.1 {
                    (s.1, s.2) = (mb, s.3.elapsed().as_secs_f64());
                }
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    });
    std::thread::sleep(Duration::from_secs(15));
    let half = side_of(p.tag()) / 2;
    let all: Vec<_> = (half..half + 60).flat_map(|x| (-half..half).map(move |z| (x, z))).map(|(x, z)| tile(x, z, 0)).collect();
    let mut g = p.god();
    let (mut laid, mut undone, mut died) = (0, 0, false);
    for rows in all.chunks(60).take(usize::try_from(of("LAYS")).unwrap()) {
        match p.tried(&mut g, &p.land(rows.to_vec())) {
            Some(got) if got.kind == 1 => laid += 1,
            Some(_) => break,
            None => {
                died = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_secs(of("PAUSE_S")));
    }
    while !died && undone < of("UNDOS") {
        match p.tried(&mut g, &Asked::Undo) {
            Some(got) if got.kind == 1 => undone += 1,
            Some(_) => break,
            None => died = true,
        }
        std::thread::sleep(Duration::from_secs(of("PAUSE_S")));
    }
    drop(g);
    std::thread::sleep(Duration::from_secs(of("WAIT_S")));
    let folder = p.w.dir.join("checkpoints");
    let points = || {
        let all = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let mut all: Vec<_> = all.map(|e| format!("{} {} MB", e.file_name().to_string_lossy(), e.metadata().map_or(0, |m| m.len() >> 20))).collect();
        all.sort();
        all.join(", ")
    };
    println!("STEP laid {laid}, undone {undone}, died {died}, log {} MB, points {}", p.log_bytes() >> 20, points());
    p.let_go();
    let name = format!("worldd@{}.service", p.name);
    let (status, log) = (p.base.join("unit/status"), p.base.join("unit/log"));
    for n in 1..=5 {
        let t = Instant::now();
        assert!(p.systemctl(&["stop", &name]).status().unwrap().success());
        let stop = t.elapsed().as_secs_f64();
        let how = std::fs::read_to_string(&status).unwrap_or_default();
        println!("STEP stop {n}: {stop:.1} s, ended {:?}, log {} MB, points {}", how.trim(), p.log_bytes() >> 20, points());
        let was = std::fs::metadata(&log).map_or(0, |m| m.len());
        assert!(p.systemctl(&["restart", &name]).status().unwrap().success());
        let t = Instant::now();
        while !status.exists() && t.elapsed() < Duration::from_secs(45) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let ended = std::fs::read_to_string(&status).ok();
        println!("STEP start {n}: ended {ended:?} after {:.1} s, log {} MB, points {}", t.elapsed().as_secs_f64(), p.log_bytes() >> 20, points());
        let said = std::fs::read(&log).unwrap_or_default();
        let said = String::from_utf8_lossy(&said[usize::try_from(was).unwrap().min(said.len())..]).replace(&p.name, "<world>");
        for l in said.lines().take(60) {
            println!("SAID {n} {}", l.chars().take(170).collect::<String>());
        }
        if ended.is_none() {
            break;
        }
    }
    for (pid, most, at, _) in seen.lock().unwrap().iter() {
        println!("STEP process {pid}: most {most} MB, {at:.1} s after it began");
    }
}

/// systemd's own word for the unit, `systemctl` being the machine's and not this test's.
fn unit_says(unit: &str) -> String {
    let out = Command::new("/usr/bin/systemctl")
        .args(["show", unit, "-p", "ActiveState", "-p", "SubState", "-p", "NRestarts", "-p", "ExecMainStatus", "-p", "Result", "-p", "MainPID", "-p", "MemoryMax"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().replace('\n', " ")
}

fn does(program: &str, args: &[&str], envs: &[(String, String)]) -> bool {
    let out = Command::new(program).args(args).envs(envs.iter().cloned()).output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let shown: Vec<_> = args.iter().map(|a| if a.contains("worldd@") { "worldd@<world>.service" } else if a.len() == 32 || a.len() > 60 { "<world>" } else { a }).collect();
    let said = said.trim().replace('\n', " | ");
    let from = said.chars().count().saturating_sub(900);
    println!("STEP $ {} {}: {} {}", program.rsplit('/').next().unwrap(), shown.join(" "), out.status, said.chars().skip(from).collect::<String>());
    out.status.success()
}

/// The same under the repository's own unit and the machine's systemd: the world runs there from before its edits; then
/// `systemctl restart`, as a release asks. Held or not after 150 s; if it is down or held, more memory once and `unhold`.
#[test]
#[ignore = "a trial's"]
fn land_extended_under_its_unit() {
    let tag = "r";
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    let mut p = Place::new(tag, &library, &things, 12, &[]);
    p.has_a_creator();
    p.switched(Place::restart);
    if std::env::var_os("THERE_FORWARD").is_some() {
        println!("STEP moved to the new build: {}", p.forward());
    }
    let of = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let unit = format!("worldd@{}.service", p.name);
    let mut c = Command::new("true");
    p.env(&mut c);
    let mut envs: Vec<(String, String)> = c
        .get_envs()
        .filter_map(|(k, v)| Some((k.to_str()?.to_owned(), v?.to_str()?.to_owned())))
        .filter(|(k, v)| !v.is_empty() && !["PATH", "UNIT_DIR", "UNIT_RAW", "UNIT_RAW_BUILD"].contains(&k.as_str()))
        .collect();
    envs.push(("WORLDD_SOCKET".into(), p.socket.display().to_string()));
    let over = PathBuf::from(format!("/etc/systemd/system/{unit}.d"));
    std::fs::create_dir_all(&over).unwrap();
    let lines: Vec<_> = envs.iter().map(|(k, v)| format!("Environment=\"{k}={v}\"")).collect();
    std::fs::write(over.join("20-test.conf"), format!("[Service]\n{}\n", lines.join("\n"))).unwrap();
    does("/usr/bin/systemctl", &["daemon-reload"], &[]);
    p.let_go();
    assert!(p.systemctl(&["stop", &unit]).status().unwrap().success());
    does("/usr/bin/systemctl", &["start", &unit], &[]);
    p.take_up();
    println!("STEP under its unit: {}", unit_says(&unit));
    std::thread::sleep(Duration::from_secs(20));
    let half = side_of(p.tag()) / 2;
    let all: Vec<_> = (half..half + 60).flat_map(|x| (-half..half).map(move |z| (x, z))).map(|(x, z)| tile(x, z, 0)).collect();
    let mut g = p.god();
    let (mut laid, mut undone, mut died) = (0, 0, false);
    for rows in all.chunks(60).take(usize::try_from(of("LAYS")).unwrap()) {
        match p.tried(&mut g, &p.land(rows.to_vec())) {
            Some(got) if got.kind == 1 => {
                laid += 1;
                p.keep();
            }
            Some(_) => break,
            None => {
                died = true;
                break;
            }
        }
    }
    while !died && undone < of("UNDOS") {
        match p.tried(&mut g, &Asked::Undo) {
            Some(got) if got.kind == 1 => {
                undone += 1;
                p.keep();
            }
            Some(_) => break,
            None => died = true,
        }
    }
    drop(g);
    std::thread::sleep(Duration::from_secs(of("WAIT_S")));
    p.keep();
    println!("STEP laid {laid}, undone {undone}, died {died}; {}; {}", p.log_told(), unit_says(&unit));
    let tiles = if died { 0 } else { p.tiles_now() };
    p.let_go();
    does("/usr/bin/systemctl", &["restart", &unit], &[]);
    let t = Instant::now();
    let mut said = String::new();
    while t.elapsed() < Duration::from_secs(150) {
        let now = unit_says(&unit);
        if now != said {
            println!("STEP {:>5.1} s: {now}", t.elapsed().as_secs_f64());
            said = now;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    println!("STEP after 150 s: {}; {}", p.log_told(), unit_says(&unit));
    if !said.contains("ActiveState=active") {
        // The way out: more memory once, the hold let go, the start.
        does("/usr/bin/systemctl", &["set-property", "--runtime", &unit, "MemoryMax=8G"], &[]);
        let name = p.name.clone();
        does("/usr/local/lib/souls/supervisor", &["unhold", &name], &envs);
        does("/usr/bin/systemctl", &["start", &unit], &[]);
        std::thread::sleep(Duration::from_secs(60));
        println!("STEP with 8 GB, after 60 s: {}; {}", p.log_told(), unit_says(&unit));
    }
    if unit_says(&unit).contains("ActiveState=active") {
        p.take_up();
        p.keep();
        println!("STEP every Soul connected; tiles before {tiles}, now {}; lost {:?}", p.tiles_now(), p.lost.borrow());
        p.let_go();
        // Back at its own limit: does the next start stay under it?
        let _ = std::fs::remove_file(format!("/run/systemd/system.control/{unit}.d/50-MemoryMax.conf"));
        does("/usr/bin/systemctl", &["daemon-reload"], &[]);
        does("/usr/bin/systemctl", &["restart", &unit], &[]);
        std::thread::sleep(Duration::from_secs(60));
        println!("STEP at its own limit again, after 60 s: {}; {}", p.log_told(), unit_says(&unit));
    }
    does("/usr/bin/systemctl", &["stop", &unit], &[]);
    let _ = std::fs::remove_dir_all(&over);
}

impl Place {
    /// What the read-only command says of this world's folder.
    fn log_told(&self) -> String {
        let out = Command::new("bash").arg(given("THERE_READ")).env("DIRS", &self.w.dir).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_owned() + String::from_utf8_lossy(&out.stderr).trim()
    }
}

impl Place {
    /// The log read into what was kept; a cut that took records never read here is said, not the end of the trial.
    fn kept_now(&self) {
        static GONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if GONE.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.keep()));
        if read.is_err() {
            GONE.store(true, std::sync::atomic::Ordering::Relaxed);
            println!("STEP   (the log was cut past what was read here: its records are not compared from here on)");
        }
    }

    /// `seconds` pass, the log read every few of them, so that a cut takes nothing unread.
    fn kept_for(&self, seconds: u64) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(seconds) {
            self.kept_now();
            std::thread::sleep(Duration::from_secs(2));
        }
    }

    /// `unit` for `seconds`: when it was started anew, and how it stands then.
    fn watched(&self, unit: &str, seconds: u64) -> bool {
        let count = |s: &str| s.split_whitespace().find_map(|w| w.strip_prefix("NRestarts=")).unwrap_or("").to_owned();
        let (t, mut last, mut begun) = (Instant::now(), count(&unit_says(unit)), Vec::new());
        let mut most: Vec<(String, u64)> = Vec::new();
        let mut read = Instant::now();
        while t.elapsed() < Duration::from_secs(seconds) {
            let now = count(&unit_says(unit));
            if now != last {
                begun.push(format!("{:.0}", t.elapsed().as_secs_f64()));
                last = now;
            }
            if read.elapsed() > Duration::from_secs(5) {
                self.kept_now();
                read = Instant::now();
            }
            let says = unit_says(unit);
            let pid = says.split_whitespace().find_map(|w| w.strip_prefix("MainPID=")).unwrap_or("0").to_owned();
            let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
            let line = status.lines().find(|l| l.starts_with("VmHWM")).unwrap_or("");
            let mb = line.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024;
            if mb > 0 && most.last().is_none_or(|m| m.0 != pid) {
                most.push((pid, 0));
            }
            if let Some(m) = most.last_mut() {
                m.1 = m.1.max(mb);
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        let says = unit_says(unit);
        let most: Vec<_> = most.iter().map(|m| m.1.to_string()).collect();
        println!("STEP {seconds} s watched: started anew at [{}] s, each held at most [{}] MB; {says}", begun.join(" "), most.join(" "));
        println!("STEP   its folder: {}", self.log_told());
        says.contains("ActiveState=active")
    }

    /// The read-only command as it is run on a machine, with the unit and all.
    fn machine_told(&self, envs: &[(String, String)]) {
        let out = Command::new("bash").arg(given("THERE_READ")).envs(envs.iter().cloned()).output().unwrap();
        for l in String::from_utf8_lossy(&out.stdout).lines().chain(String::from_utf8_lossy(&out.stderr).lines()) {
            println!("STEP   live-read: {l}");
        }
    }

    /// The last lines a start left in the journal.
    fn journal(&self, unit: &str) {
        let out = Command::new("journalctl").args(["-u", unit, "-n", "400", "-o", "cat", "--no-pager"]).output().unwrap();
        let long = out.stdout.split(|b| *b == b'\n').map(<[u8]>::len).max().unwrap_or(0);
        println!("STEP   journal: its last 400 lines are {} bytes, the longest {long}", out.stdout.len());
        let said = String::from_utf8_lossy(&out.stdout).replace(&self.name, "<world>");
        let of = |l: &&str| ["archive", "history", "claim", "held", "refus"].iter().any(|k| l.contains(k));
        let mut lines: Vec<String> = said.lines().filter(of).map(|l| l.chars().take(190).collect()).collect();
        lines.dedup();
        for l in lines.iter().rev().take(6).rev() {
            println!("STEP   journal: {l}");
        }
    }

    /// Two small edits as proof that the world takes them, and what was lost since the last look.
    fn lives(&mut self, tiles: usize) {
        self.take_up();
        let mut g = self.god();
        let far = side_of(self.tag()) / 2 - 1;
        let one = self.tried(&mut g, &self.land(vec![tile(far, far, 301)])).map(|s| (s.kind, s.why));
        let two = self.tried(&mut g, &Asked::Undo).map(|s| (s.kind, s.why));
        drop(g);
        self.kept_now();
        println!("STEP it lives: tiles before {tiles}, now {}; an edit {one:?}, its undo {two:?}; lost {:?}", self.tiles_now(), self.lost.borrow());
        self.let_go();
    }
}

/// A world whose newest minute is too large for its reader: refused how often, the way on, the way on again after an
/// ordinary restart, and what a release does with it.
#[test]
#[ignore = "a trial's"]
fn a_world_that_is_refused() {
    let tag = "r";
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    let mut p = Place::new(tag, &library, &things, 12, &[]);
    p.has_a_creator();
    p.switched(Place::restart);
    let on_new = std::env::var_os("THERE_FORWARD").is_some();
    if on_new {
        println!("STEP moved to the new build: {}", p.forward());
    }
    let of = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let unit = format!("worldd@{}.service", p.name);
    let mut c = Command::new("true");
    p.env(&mut c);
    let mut envs: Vec<(String, String)> = c
        .get_envs()
        .filter_map(|(k, v)| Some((k.to_str()?.to_owned(), v?.to_str()?.to_owned())))
        .filter(|(k, v)| !v.is_empty() && !["PATH", "UNIT_DIR", "UNIT_RAW", "UNIT_RAW_BUILD"].contains(&k.as_str()))
        .collect();
    envs.push(("WORLDD_SOCKET".into(), p.socket.display().to_string()));
    let over = PathBuf::from(format!("/etc/systemd/system/{unit}.d"));
    std::fs::create_dir_all(&over).unwrap();
    let lines: Vec<_> = envs.iter().map(|(k, v)| format!("Environment=\"{k}={v}\"")).collect();
    std::fs::write(over.join("20-test.conf"), format!("[Service]\n{}\n", lines.join("\n"))).unwrap();
    does("/usr/bin/systemctl", &["daemon-reload"], &[]);
    does("/usr/bin/systemctl", &["set-property", "--runtime", &unit, "MemoryMax=8G"], &[]);
    p.let_go();
    assert!(p.systemctl(&["stop", &unit]).status().unwrap().success());
    does("/usr/bin/systemctl", &["start", &unit], &[]);
    p.take_up();
    std::thread::sleep(Duration::from_secs(20));
    p.machine_told(&envs);
    let half = side_of(p.tag()) / 2;
    let all: Vec<_> = (half..half + 60).flat_map(|x| (-half..half).map(move |z| (x, z))).map(|(x, z)| tile(x, z, 0)).collect();
    // Laid and undone from the first seconds of a minute of the clock, so that all of it is one minute's.
    let into = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 60;
    std::thread::sleep(Duration::from_secs(62 - into));
    p.kept_now();
    let mut g = p.god();
    let t = Instant::now();
    let (mut laid, mut undone) = (0, 0);
    for rows in all.chunks(60).take(9) {
        laid += u64::from(p.tried(&mut g, &p.land(rows.to_vec())).is_some_and(|s| s.kind == 1));
        p.kept_now();
    }
    for _ in 0..of("UNDOS") {
        undone += u64::from(p.tried(&mut g, &Asked::Undo).is_some_and(|s| s.kind == 1));
        p.kept_now();
    }
    drop(g);
    println!("STEP laid {laid}, undone {undone} in {:.0} s", t.elapsed().as_secs_f64());
    p.kept_for(75);
    let tiles = p.tiles_now();
    p.machine_told(&envs);
    p.journal(&unit);
    p.let_go();
    println!("STEP ---- an ordinary restart, as a release asks");
    does("/usr/bin/systemctl", &["restart", &unit], &[]);
    let up = p.watched(&unit, of("WATCH_S"));
    p.journal(&unit);
    p.machine_told(&envs);
    if up {
        println!("STEP it was not refused; once more");
        does("/usr/bin/systemctl", &["restart", &unit], &[]);
        p.watched(&unit, 60);
        p.journal(&unit);
    }
    if let Ok(to) = std::env::var("KEEP_TO") {
        does("/usr/bin/systemctl", &["stop", &unit], &[]);
        let from = p.base.display().to_string();
        does("/usr/bin/tar", &["czf", &to, "-C", &from, "m/worlds", "store"], &[]);
    }
    let on = given("THERE_ON").display().to_string();
    let name = p.name.clone();
    for n in 1..=2 {
        println!("STEP ---- the way on, {n}");
        does("bash", &[&on, &name], &envs);
        if !p.watched(&unit, 75) {
            p.journal(&unit);
            continue;
        }
        p.machine_told(&envs);
        p.journal(&unit);
        p.lives(tiles);
        println!("STEP ---- an ordinary restart after it");
        does("/usr/bin/systemctl", &["restart", &unit], &[]);
        p.watched(&unit, 45);
    }
    if !on_new {
        println!("STEP ---- a release moves it while it is refused");
        let (new, dir) = (p.new.clone(), p.w.dir.display().to_string());
        let kinds = given("THERE_NEW_KINDS").display().to_string();
        let worldd = given("THERE_NEW").display().to_string();
        does(&worldd, &["entries", "stage", "--dir", &dir, "--kinds", &kinds], &envs);
        let deploy = given("THERE_BIN").join("deploy").display().to_string();
        let t = Instant::now();
        does(&deploy, &[&name, &new, "--window-s", "10"], &envs);
        println!("STEP deploy took {:.0} s", t.elapsed().as_secs_f64());
        p.watched(&unit, 45);
        p.journal(&unit);
        does("bash", &[&on, &name], &envs);
        if p.watched(&unit, 75) {
            p.lives(tiles);
        }
    }
    does("/usr/bin/systemctl", &["stop", &unit], &[]);
    let _ = std::fs::remove_dir_all(&over);
}

/// A release's step for one world: it runs on the earlier build with such a minute stored and its saver stopped, as a
/// world would before a release; its entries are staged and the real `deploy` moves it, in the release's own words. Then
/// what the release's look says, a second start, two edits, the way back and a second start there.
#[test]
#[ignore = "a trial's"]
fn a_release_takes_such_a_world() {
    let tag = "r";
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    let mut p = Place::new(tag, &library, &things, 12, &[]);
    p.has_a_creator();
    p.switched(Place::restart);
    let of = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let limit = std::env::var("LIMIT").unwrap_or("2G".into());
    let unit = format!("worldd@{}.service", p.name);
    let mut c = Command::new("true");
    p.env(&mut c);
    let mut envs: Vec<(String, String)> = c
        .get_envs()
        .filter_map(|(k, v)| Some((k.to_str()?.to_owned(), v?.to_str()?.to_owned())))
        .filter(|(k, v)| !v.is_empty() && !["PATH", "UNIT_DIR", "UNIT_RAW", "UNIT_RAW_BUILD"].contains(&k.as_str()))
        .collect();
    envs.push(("WORLDD_SOCKET".into(), p.socket.display().to_string()));
    let over = PathBuf::from(format!("/etc/systemd/system/{unit}.d"));
    std::fs::create_dir_all(&over).unwrap();
    let lines: Vec<_> = envs.iter().map(|(k, v)| format!("Environment=\"{k}={v}\"")).collect();
    std::fs::write(over.join("20-test.conf"), format!("[Service]\n{}\n", lines.join("\n"))).unwrap();
    does("/usr/bin/systemctl", &["daemon-reload"], &[]);
    does("/usr/bin/systemctl", &["set-property", "--runtime", &unit, "MemoryMax=8G"], &[]);
    p.let_go();
    assert!(p.systemctl(&["stop", &unit]).status().unwrap().success());
    does("/usr/bin/systemctl", &["start", &unit], &[]);
    let made_on_new = std::env::var("MADE_ON").is_ok_and(|m| m == "new");
    let (new, old, name, dir) = (p.new.clone(), p.old.clone(), p.name.clone(), p.w.dir.display().to_string());
    let (new_kinds, old_kinds) = (given("THERE_NEW_KINDS").display().to_string(), given("THERE_OLD_KINDS").display().to_string());
    let deploy = given("THERE_BIN").join("deploy").display().to_string();
    if made_on_new {
        println!("STEP ---- first moved, then the minute is made on the new build");
        does(&given("THERE_NEW").display().to_string(), &["entries", "stage", "--dir", &dir, "--kinds", &new_kinds], &envs);
        does(&deploy, &[&name, &new, "--window-s", "10"], &envs);
    }
    p.take_up();
    std::thread::sleep(Duration::from_secs(15));
    let half = side_of(p.tag()) / 2;
    let all: Vec<_> = (half..half + 60).flat_map(|x| (-half..half).map(move |z| (x, z))).map(|(x, z)| tile(x, z, 0)).collect();
    let into = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 60;
    std::thread::sleep(Duration::from_secs(62 - into));
    p.kept_now();
    let mut g = p.god();
    let (mut laid, mut undone) = (0, 0);
    for rows in all.chunks(60).take(9) {
        laid += u64::from(p.tried(&mut g, &p.land(rows.to_vec())).is_some_and(|s| s.kind == 1));
        p.kept_now();
    }
    for _ in 0..of("UNDOS") {
        undone += u64::from(p.tried(&mut g, &Asked::Undo).is_some_and(|s| s.kind == 1));
        p.kept_now();
    }
    drop(g);
    println!("STEP laid {laid}, undone {undone}");
    p.kept_for(150);
    let tiles = p.tiles_now();
    does("/usr/bin/systemctl", &["set-property", "--runtime", &unit, &format!("MemoryMax={limit}")], &[]);
    p.machine_told(&envs);
    p.let_go();
    let since = String::from_utf8(Command::new("date").args(["-u", "+%FT%TZ"]).output().unwrap().stdout).unwrap().trim().to_owned();
    let look = |p: &Place| {
        let root = p.base.join("m").display().to_string();
        does("node", &[&given("THERE_LOOK").display().to_string(), "--restarts", "--root", &root, "--since", &since], &[]);
    };
    println!("STEP ---- the release's step, limit {limit}");
    let t = Instant::now();
    if made_on_new {
        println!("STEP it is there already: an ordinary restart instead");
        does("/usr/bin/systemctl", &["restart", &unit], &[]);
    } else {
        does(&given("THERE_NEW").display().to_string(), &["entries", "stage", "--dir", &dir, "--kinds", &new_kinds], &envs);
        does(&deploy, &[&name, &new, "--window-s", "60"], &envs);
        println!("STEP deploy took {:.0} s", t.elapsed().as_secs_f64());
    }
    let up = p.watched(&unit, 60);
    p.journal(&unit);
    p.machine_told(&envs);
    look(&p);
    if up {
        p.lives(tiles);
        println!("STEP ---- a second start on it");
        does("/usr/bin/systemctl", &["restart", &unit], &[]);
        p.watched(&unit, 75);
        p.journal(&unit);
        p.machine_told(&envs);
        println!("STEP ---- the way back");
        does(&deploy, &["rollback", &name, &old, "--from", &new, "--kinds", &old_kinds], &envs);
        p.watched(&unit, 75);
        p.journal(&unit);
        does("/usr/bin/systemctl", &["restart", &unit], &[]);
        println!("STEP ---- the earlier build's second start");
        p.watched(&unit, 45);
        p.machine_told(&envs);
        look(&p);
    }
    println!("STEP lost {:?}", p.lost.borrow());
    does("/usr/bin/systemctl", &["stop", &unit], &[]);
    let _ = std::fs::remove_dir_all(&over);
}

/// The most each process of `unit` has held, by the machine's own count, looked at ten times a second.
#[derive(Clone, Default)]
struct Peaks(std::sync::Arc<std::sync::Mutex<Vec<(String, u64)>>>);

impl Peaks {
    fn of(unit: &str) -> Peaks {
        let (p, unit) = (Peaks::default(), unit.to_owned());
        let all = p.clone();
        std::thread::spawn(move || {
            loop {
                let out = Command::new("/usr/bin/systemctl").args(["show", &unit, "-p", "MainPID", "--value"]).output().unwrap();
                let pid = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                for _ in 0..8 {
                    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
                    let line = status.lines().find(|l| l.starts_with("VmHWM")).unwrap_or("");
                    let mb = line.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024;
                    if mb > 0 {
                        let mut all = all.0.lock().unwrap();
                        match all.iter_mut().find(|m| m.0 == pid) {
                            Some(m) => m.1 = m.1.max(mb),
                            None => all.push((pid.clone(), mb)),
                        }
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
        });
        p
    }

    /// What is known since the last look; the process that runs now is told again at the next.
    fn told(&self, stage: &str) {
        let mut all = self.0.lock().unwrap();
        println!("STEP   {stage}: processes held at most {:?} MB", all.iter().map(|m| m.1).collect::<Vec<_>>());
        let last = all.pop();
        all.clear();
        all.extend(last);
    }
}

impl Place {
    /// This world's place is taken by a fork of a template of the same facts, both made by the earlier build's own
    /// programs, as a world made on the site is.
    fn becomes_a_fork(&mut self) {
        self.let_go();
        self.away.clear();
        let unit = format!("worldd@{}.service", self.name);
        assert!(self.systemctl(&["stop", &unit]).status().unwrap().success());
        std::fs::remove_dir_all(&self.w.dir).unwrap();
        let at = |n: &str| self.base.join(n).display().to_string();
        let old = given("THERE_OLD").display().to_string();
        let templates = given("THERE_TEMPLATES").display().to_string();
        // The empty template's own facts, its ground of 16 tiles made `side_of` by `side_of` in one piece.
        let mut facts = json::parse(&std::fs::read_to_string(given("THERE_EMPTY")).unwrap()).unwrap();
        let json::Value::Obj(top) = &mut facts else { panic!("facts") };
        let ground = top.iter_mut().find(|(k, _)| k == "ground").map(|(_, v)| v).unwrap();
        let json::Value::Obj(ground) = ground else { panic!("its ground") };
        let half = side_of("r") / 2;
        let mut tiles = Vec::new();
        for tz in -half..half {
            for tx in -half..half {
                let Value::Array(t) = tile(tx, tz, 0) else { unreachable!() };
                let (Value::Bytes(h), Value::Bytes(c)) = (&t[2], &t[3]) else { unreachable!() };
                let text = format!(r#"{{"tx":{tx},"tz":{tz},"heights":"{}","classes":"{}"}}"#, base64_of(h), base64_of(c));
                tiles.push(json::parse(&text).unwrap());
            }
        }
        ground.iter_mut().find(|(k, _)| k == "tiles").unwrap().1 = json::Value::Arr(tiles);
        let text = facts.to_json();
        std::fs::write(at("fork.facts.json"), &text).unwrap();
        let node = import_eden::load(&text).expect("the facts load").nodes["ground"];
        let lib = given("THERE_OLD_KINDS").display().to_string();
        assert!(does(&old, &["seed", "--facts", &at("fork.facts.json"), "--souls", "0", "--at", "0,0", "--entries", &lib, "--dir", &at("sup")], &[]));
        assert!(does(&templates, &[&at("fork.facts.json"), &at("out"), "--name", "t", "--support", &at("sup")], &[]));
        let (t, through) = (at("out/t"), format!("{}:1", "c3".repeat(16)));
        assert!(does(&old, &["fork", "--from", &format!("{t}/ckpt"), "--template", &t, "--to", &at("fork"), "--through", &through], &[]));
        let meta = std::fs::read_to_string(self.base.join("fork/world.json")).unwrap();
        let meta = json::parse(&meta).unwrap();
        let name = meta.get("name").and_then(json::Value::str).unwrap().to_owned();
        let lineage: [u8; 16] = from_hex(name.split('-').next().unwrap()).unwrap().try_into().unwrap();
        let dir = self.base.join("m/worlds").join(&name);
        std::fs::rename(self.base.join("fork"), &dir).unwrap();
        self.socket = self.base.join("run").join(format!("{name}.sock"));
        self.name = name;
        self.w = Seeded { dir, souls: Vec::new(), root: Id::new(Scope(lineage), 0).unwrap(), ground: node };
        self.kept.borrow_mut().clear();
        self.lost.borrow_mut().clear();
    }

    /// When one of the stored minutes of its history began, from its file's name.
    fn a_minute(&self) -> Option<u64> {
        let days = std::fs::read_dir(self.w.dir.join("history/bundles")).ok()?.flatten();
        let files = days.flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten());
        files.filter_map(|f| f.file_name().to_string_lossy().split('-').next()?.parse::<u64>().ok()).max()
    }

    /// One edit and its undo, and what of the log was lost.
    fn a_fork_lives(&self) {
        let mut g = self.god();
        let far = side_of("r") / 2 - 1;
        let one = self.tried(&mut g, &self.land(vec![tile(-far, -far, 301)])).map(|s| (s.kind, s.why));
        let two = self.tried(&mut g, &Asked::Undo).map(|s| (s.kind, s.why));
        drop(g);
        self.kept_now();
        println!("STEP it lives: an edit {one:?}, its undo {two:?}; lost {:?}", self.lost.borrow());
    }
}

/// Up since its last ordinary start, with no start of its own after it.
fn stands(unit: &str) -> bool {
    let s = unit_says(unit);
    s.contains("ActiveState=active") && s.contains("NRestarts=0 ")
}

/// A fork whose ground is in one piece, dug `DIGS` times or made larger within one minute, on the earlier build under
/// its own limit. `THEN=old`: started again there, twice. Then a release's step, with more memory if it does not stand.
#[test]
#[ignore = "a trial's"]
fn a_fork_is_dug() {
    let tag = "r";
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    let mut p = Place::new(tag, &library, &things, 12, &[]);
    p.becomes_a_fork();
    p.has_a_creator();
    let of = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let limit = std::env::var("LIMIT").unwrap_or("2G".into());
    let unit = format!("worldd@{}.service", p.name);
    let mut c = Command::new("true");
    p.env(&mut c);
    let mut envs: Vec<(String, String)> = c
        .get_envs()
        .filter_map(|(k, v)| Some((k.to_str()?.to_owned(), v?.to_str()?.to_owned())))
        .filter(|(k, v)| !v.is_empty() && !["PATH", "UNIT_DIR", "UNIT_RAW", "UNIT_RAW_BUILD"].contains(&k.as_str()))
        .collect();
    envs.push(("WORLDD_SOCKET".into(), p.socket.display().to_string()));
    let over = PathBuf::from(format!("/etc/systemd/system/{unit}.d"));
    std::fs::create_dir_all(&over).unwrap();
    let lines: Vec<_> = envs.iter().map(|(k, v)| format!("Environment=\"{k}={v}\"")).collect();
    std::fs::write(over.join("20-test.conf"), format!("[Service]\n{}\n", lines.join("\n"))).unwrap();
    does("/usr/bin/systemctl", &["daemon-reload"], &[]);
    let give = |mb: &str| does("/usr/bin/systemctl", &["set-property", "--runtime", &unit, &format!("MemoryMax={mb}")], &[]);
    give(&limit);
    let (new, old, name, dir) = (p.new.clone(), p.old.clone(), p.name.clone(), p.w.dir.display().to_string());
    let supervisor = given("THERE_BIN").join("supervisor").display().to_string();
    let on_new = std::env::var("FIRST").is_ok_and(|t| t == "new");
    assert!(does(&supervisor, &["pin", &name, if on_new { &new } else { &old }], &envs));
    println!("STEP the fork's changes are made on the {} build", if on_new { "new" } else { "earlier" });
    let (new_kinds, old_kinds) = (given("THERE_NEW_KINDS").display().to_string(), given("THERE_OLD_KINDS").display().to_string());
    let deploy = given("THERE_BIN").join("deploy").display().to_string();
    let peaks = Peaks::of(&unit);
    does("/usr/bin/systemctl", &["start", &unit], &[]);
    drop(connect_socket(&p.socket));
    std::thread::sleep(Duration::from_secs(20));
    println!("STEP a fork runs on the earlier build: {}", unit_says(&unit));
    p.machine_told(&envs);
    peaks.told("its start");
    // From the first second of one of its history's minutes, which count from its own first change.
    p.kept_now();
    let clock = || u64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros()).unwrap();
    let first = p.a_minute();
    println!("STEP one of its minutes began {:?} s ago", first.map(|f| (clock() as f64 - f as f64) / 1e6));
    let first = first.unwrap_or(0);
    let minute = || (i64::try_from(clock()).unwrap() - i64::try_from(first).unwrap()).div_euclid(60_000_000);
    let left = 60_000_000 - (i64::try_from(clock()).unwrap() - i64::try_from(first).unwrap()).rem_euclid(60_000_000);
    std::thread::sleep(Duration::from_micros(u64::try_from(left).unwrap() + 700_000));
    let half = side_of(p.tag()) / 2;
    let mut g = p.god();
    let (from, t) = (minute(), Instant::now());
    let (mut taken, mut refused, mut died) = (0, Vec::new(), false);
    let mut take = |got: Option<Said>| match got {
        Some(s) if s.kind == 1 => taken += 1,
        Some(s) => refused.push(s.why),
        None => died = true,
    };
    let digs = i64::try_from(of("DIGS")).unwrap();
    if digs > 0 {
        let far: Vec<_> = (-half..half).flat_map(|x| (-half..half).map(move |z| (x, z))).filter(|(x, z)| x.abs() >= 4 || z.abs() >= 4).collect();
        for n in 0..digs {
            let (x, z) = far[usize::try_from(n).unwrap() % far.len()];
            let one = Instant::now();
            take(p.tried(&mut g, &p.land(vec![tile(x, z, 300 + n)])));
            std::thread::sleep(Duration::from_millis(of("EVERY_MS")).saturating_sub(one.elapsed()));
        }
    } else {
        let all: Vec<_> = (half..half + 60).flat_map(|x| (-half..half).map(move |z| (x, z))).map(|(x, z)| tile(x, z, 0)).collect();
        let apart = |one: Instant| std::thread::sleep(Duration::from_millis(of("EVERY_MS")).saturating_sub(one.elapsed()));
        for rows in all.chunks(60).take(9) {
            let one = Instant::now();
            take(p.tried(&mut g, &p.land(rows.to_vec())));
            apart(one);
        }
        for _ in 0..of("UNDOS") {
            let one = Instant::now();
            take(p.tried(&mut g, &Asked::Undo));
            apart(one);
        }
    }
    drop(g);
    refused.dedup();
    println!("STEP {taken} edits taken in {:.0} s, all in one of its minutes: {}; refused {refused:?}, the world died: {died}", t.elapsed().as_secs_f64(), from == minute());
    p.kept_for(150);
    println!("STEP 150 s later: {}", unit_says(&unit));
    p.machine_told(&envs);
    p.journal(&unit);
    peaks.told("on the earlier build");
    let since = String::from_utf8(Command::new("date").args(["-u", "+%FT%TZ"]).output().unwrap().stdout).unwrap().trim().to_owned();
    if on_new || std::env::var("THEN").is_ok_and(|t| t == "old") {
        for n in 1..=2 {
            println!("STEP ---- started again on the same build, {n}");
            does("/usr/bin/systemctl", &["restart", &unit], &[]);
            p.watched(&unit, 90);
            p.journal(&unit);
            p.machine_told(&envs);
            peaks.told("started again there");
        }
    }
    if on_new {
        p.a_fork_lives();
        println!("STEP lost {:?}", p.lost.borrow());
        does("/usr/bin/systemctl", &["stop", &unit], &[]);
        let _ = std::fs::remove_dir_all(&over);
        return;
    }
    let mut at = String::new();
    for more in [limit.as_str(), "3G", "8G"] {
        println!("STEP ---- the release's step, limit {more}");
        if more != limit {
            give(more);
            does(&supervisor, &["unhold", &name], &envs);
        }
        let t = Instant::now();
        does(&given("THERE_NEW").display().to_string(), &["entries", "stage", "--dir", &dir, "--kinds", &new_kinds], &envs);
        let ok = does(&deploy, &[&name, &new, "--window-s", "60"], &envs);
        println!("STEP deploy {ok}, took {:.0} s; stands {}", t.elapsed().as_secs_f64(), stands(&unit));
        p.watched(&unit, 60);
        p.journal(&unit);
        p.machine_told(&envs);
        peaks.told("the release's step");
        let root = p.base.join("m").display().to_string();
        does("node", &[&given("THERE_LOOK").display().to_string(), "--restarts", "--root", &root, "--since", &since], &[]);
        at = more.to_owned();
        if ok && stands(&unit) {
            println!("STEP IT IS OVER at {more}");
            p.a_fork_lives();
            break;
        }
    }
    for n in 1..=2 {
        println!("STEP ---- an ordinary restart on the new build, {n}, limit {limit} (it came over at {at})");
        give(&limit);
        does("/usr/bin/systemctl", &["restart", &unit], &[]);
        p.watched(&unit, 75);
        p.journal(&unit);
        p.machine_told(&envs);
        peaks.told("started again on the new build");
    }
    println!("STEP ---- the way back");
    does(&deploy, &["rollback", &name, &old, "--from", &new, "--kinds", &old_kinds], &envs);
    p.watched(&unit, 75);
    p.journal(&unit);
    p.machine_told(&envs);
    peaks.told("the way back");
    does("/usr/bin/systemctl", &["restart", &unit], &[]);
    p.watched(&unit, 60);
    peaks.told("started again after it");
    println!("STEP lost {:?}", p.lost.borrow());
    does("/usr/bin/systemctl", &["stop", &unit], &[]);
    let _ = std::fs::remove_dir_all(&over);
}

/// N54, trial: the same fork on one build, its ground turned into blocks first where `TURN=1`: `DIGS` digs, or
/// `ENLARGE` enlargements, within one of its minutes; 150 s of rest and two restarts; then the same again and a restart
/// at once, the minute still open.
#[test]
#[ignore = "a trial's"]
fn a_fork_is_dug_on_one_build() {
    let tag = "r";
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    let mut p = Place::new(tag, &library, &things, 12, &[]);
    p.becomes_a_fork();
    p.has_a_creator();
    let of = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let limit = std::env::var("LIMIT").unwrap_or("2G".into());
    let unit = format!("worldd@{}.service", p.name);
    let mut c = Command::new("true");
    p.env(&mut c);
    let mut envs: Vec<(String, String)> = c
        .get_envs()
        .filter_map(|(k, v)| Some((k.to_str()?.to_owned(), v?.to_str()?.to_owned())))
        .filter(|(k, v)| !v.is_empty() && !["PATH", "UNIT_DIR", "UNIT_RAW", "UNIT_RAW_BUILD"].contains(&k.as_str()))
        .collect();
    envs.push(("WORLDD_SOCKET".into(), p.socket.display().to_string()));
    let over = PathBuf::from(format!("/etc/systemd/system/{unit}.d"));
    std::fs::create_dir_all(&over).unwrap();
    let lines: Vec<_> = envs.iter().map(|(k, v)| format!("Environment=\"{k}={v}\"")).collect();
    std::fs::write(over.join("20-test.conf"), format!("[Service]\n{}\n", lines.join("\n"))).unwrap();
    does("/usr/bin/systemctl", &["daemon-reload"], &[]);
    does("/usr/bin/systemctl", &["set-property", "--runtime", &unit, &format!("MemoryMax={limit}")], &[]);
    let (new, name) = (p.new.clone(), p.name.clone());
    let supervisor = given("THERE_BIN").join("supervisor").display().to_string();
    let deploy = given("THERE_BIN").join("deploy").display().to_string();
    assert!(does(&supervisor, &["pin", &name, &new], &envs));
    let peaks = Peaks::of(&unit);
    does("/usr/bin/systemctl", &["start", &unit], &[]);
    drop(connect_socket(&p.socket));
    std::thread::sleep(Duration::from_secs(20));
    p.machine_told(&envs);
    peaks.told("its start");
    if of("TURN") > 0 {
        let ok = does(&deploy, &["tiles", &name, "--into-blocks", "--window-s", "20"], &envs);
        println!("STEP TURNED {ok}: tiles {}", p.health_of("tiles"));
        does(&deploy, &["tiles", &name], &envs);
        std::thread::sleep(Duration::from_secs(20));
        peaks.told("the turn's start");
    }
    let clock = || i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros()).unwrap();
    let half = side_of(p.tag()) / 2;
    let far: Vec<_> = (-half..half).flat_map(|x| (-half..half).map(move |z| (x, z))).filter(|(x, z)| x.abs() >= 4 || z.abs() >= 4).collect();
    let wider: Vec<_> = (half..half + 60).flat_map(|x| (-half..half).map(move |z| (x, z))).map(|(x, z)| tile(x, z, 0)).collect();
    let mut dug = 0_i64;
    let mut digs: Vec<(i64, i64, i64)> = Vec::new();
    for part in 1..=2 {
        p.kept_now();
        let first = i64::try_from(p.a_minute().unwrap_or(0)).unwrap();
        let left = 60_000_000 - (clock() - first).rem_euclid(60_000_000);
        std::thread::sleep(Duration::from_micros(u64::try_from(left).unwrap() + 700_000));
        let minute = || (clock() - first).div_euclid(60_000_000);
        let (from, t) = (minute(), Instant::now());
        let (mut taken, mut within, mut refused, mut died, mut took) = (0, 0, Vec::new(), 0, Vec::new());
        let mut g = p.god();
        let pieces: Vec<_> = wider.chunks(60).skip(if part == 1 { 0 } else { usize::try_from(of("ENLARGE")).unwrap() }).take(usize::try_from(of("ENLARGE")).unwrap()).collect();
        let edits = if pieces.is_empty() { usize::try_from(of("DIGS")).unwrap() } else { pieces.len() };
        for n in 0..edits {
            let asked = if pieces.is_empty() {
                let (x, z) = far[usize::try_from(dug).unwrap() % far.len()];
                dug += 1;
                digs.push((x, z, 300 + dug));
                p.land(under(x, z).into_iter().map(|(x, z)| tile(x, z, 300 + dug)).collect())
            } else {
                p.land(pieces[n].to_vec())
            };
            let one = Instant::now();
            match p.tried(&mut g, &asked) {
                Some(s) if s.kind == 1 => {
                    taken += 1;
                    within += u32::from(from == minute());
                }
                Some(s) => refused.push(s.why),
                None => died += 1,
            }
            took.push(one.elapsed().as_millis());
            if died > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(of("EVERY_MS")).saturating_sub(one.elapsed()));
        }
        drop(g);
        refused.dedup();
        took.sort_unstable();
        let at = |n: usize| took.get(took.len() * n / 100).copied().unwrap_or(0);
        println!(
            "STEP PART {part}: {taken} of {edits} edits taken in {:.0} s, {within} in one of its minutes; refused {refused:?}; the world died: {}; an answer took {} ms, 95 of 100 under {}, at most {}",
            t.elapsed().as_secs_f64(), died > 0, at(50), at(95), took.last().copied().unwrap_or(0)
        );
        if part == 2 {
            println!("STEP ---- started again at once, the minute open");
            does("/usr/bin/systemctl", &["restart", &unit], &[]);
            p.watched(&unit, 90);
            p.journal(&unit);
            p.machine_told(&envs);
            peaks.told("PART 2: while edited, and started again at once");
            break;
        }
        p.kept_for(150);
        println!("STEP 150 s later: {}", unit_says(&unit));
        p.machine_told(&envs);
        p.journal(&unit);
        peaks.told("PART 1: while edited and at rest");
        for n in 1..=2 {
            println!("STEP ---- started again, {n}");
            does("/usr/bin/systemctl", &["restart", &unit], &[]);
            p.watched(&unit, 75);
            p.machine_told(&envs);
            peaks.told("PART 1: started again");
        }
        if !stands(&unit) {
            println!("STEP IT IS DOWN: {}", unit_says(&unit));
            break;
        }
        if of("DIGS") > 0 && of("TURN") == 0 {
            p.minutes_stand("PART 1", &digs);
        }
        // A build of before over the store that has such a minute, and this one again.
        if let Some(back) = std::env::var_os("THERE_BACK") {
            let bytes = std::fs::read(&back).unwrap();
            let hash = supervisor::build_hash(&bytes);
            let at = supervisor::build_path(&p.base.join("m"), &hash);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::copy(&back, &at).unwrap();
            for (stage, build) in [("the build before", to_hex(&hash)), ("this build again", new.clone())] {
                println!("STEP ---- {stage}");
                does("/usr/bin/systemctl", &["stop", &unit], &[]);
                if stage == "the build before" && std::env::var_os("BARE").is_some() {
                    // Without the minutes this build saved: what the build before does then is its own.
                    fn bare(dir: &Path) -> usize {
                        let Ok(all) = std::fs::read_dir(dir) else { return 0 };
                        all.flatten()
                            .map(|e| e.path())
                            .filter(|p| p.is_dir() && !p.is_symlink())
                            .map(|p| match p.file_name().and_then(|n| n.to_str()) {
                                Some("bundles") => {
                                    std::fs::remove_dir_all(&p).unwrap();
                                    1
                                }
                                _ => bare(&p),
                            })
                            .sum()
                    }
                    println!("STEP the saved minutes are taken away: {} folders of them", bare(&p.base));
                }
                assert!(does(&supervisor, &["pin", &name, &build], &envs));
                let most = if stage == "the build before" { std::env::var("BACK_LIMIT").unwrap_or(limit.clone()) } else { limit.clone() };
                println!("STEP it may use {most}");
                does("/usr/bin/systemctl", &["set-property", "--runtime", &unit, &format!("MemoryMax={most}")], &[]);
                does("/usr/bin/systemctl", &["reset-failed", &unit], &[]);
                // A world killed three times is held until an operator lets it go; world-start.sh does this too.
                does(&supervisor, &["unhold", &name], &envs);
                does("/usr/bin/systemctl", &["start", &unit], &[]);
                p.watched(&unit, 90);
                p.journal(&unit);
                p.machine_told(&envs);
                peaks.told(stage);
                if !stands(&unit) {
                    println!("STEP IT IS DOWN on {stage}: {}", unit_says(&unit));
                    continue;
                }
                p.minutes_stand(stage, &digs);
                p.a_fork_lives();
                p.kept_for(75);
                p.minutes_stand(&format!("{stage}, a minute after an edit there"), &digs);
                if stage == "the build before" {
                    for most in [&most, &most, &limit] {
                        println!("STEP ---- {stage}, started again with {most}");
                        does("/usr/bin/systemctl", &["set-property", "--runtime", &unit, &format!("MemoryMax={most}")], &[]);
                        does("/usr/bin/systemctl", &["restart", &unit], &[]);
                        p.watched(&unit, 90);
                        p.journal(&unit);
                        p.machine_told(&envs);
                        peaks.told(&format!("{stage}, started again with {most}"));
                    }
                    println!("STEP   {stage}: {}", unit_says(&unit));
                }
            }
            break;
        }
    }
    let all = unit_says(&unit);
    println!("STEP at the end: {all}");
    if all.contains("ActiveState=active") {
        p.a_fork_lives();
    }
    println!("STEP lost {:?}", p.lost.borrow());
    does("/usr/bin/systemctl", &["stop", &unit], &[]);
    let _ = std::fs::remove_dir_all(&over);
}

impl Place {
    /// The saved history against the digs that were made: the ground's heights after every fifth dig, forwards and
    /// backwards, and the file of the fullest minute.
    fn minutes_stand(&self, stage: &str, digs: &[(i64, i64, i64)]) {
        self.kept_now();
        let kept = self.kept.borrow();
        let parts: Vec<_> = kept.values().filter(|r| !sim::recorder::is_input(r)).map(|r| replica::effects::Part::read(r).unwrap()).collect();
        let of_tiles = |c: &replica::effects::ChangeRec| matches!(&c.change, replica::effects::Change::Rows { field, .. } | replica::effects::Change::Set { field, .. } if *field == F_TILES);
        let lands = |e: &&replica::effects::Effect| e.envelope.node == self.w.ground && matches!(&e.body, replica::effects::Body::Changes(c) if c.iter().any(of_tiles));
        let times: Vec<i64> = parts.iter().flat_map(|p| p.effects.iter()).filter(lands).map(|e| e.envelope.at).collect();
        fn find(dir: &Path, name: &str) -> Option<PathBuf> {
            std::fs::read_dir(dir).ok()?.find_map(|e| {
                let p = e.ok()?.path();
                match p.is_dir() {
                    true => find(&p, name),
                    false => (p.file_name()?.to_str()? == name).then_some(p),
                }
            })
        }
        let Some(file) = parts.last().and_then(|p| find(&self.w.dir.join("views"), &to_hex(&p.header))) else {
            println!("STEP   {stage}: no header to read the history with");
            return;
        };
        let header = replica::effects::Header::read(&std::fs::read(file).unwrap()).unwrap();
        let store = supervisor::bucket::Under {
            store: self.folder(),
            prefix: match std::fs::read_to_string(self.w.dir.join("generation")) {
                Ok(l) => format!("g/{}/h/{}/{}/", l.trim(), self.name, to_hex(&self.w.root.scope().0)),
                Err(_) => format!("h/{}/{}/", self.name, to_hex(&self.w.root.scope().0)),
            },
        };
        let days = std::fs::read_dir(self.w.dir.join("history/bundles")).into_iter().flatten().flatten();
        let files = days.flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten());
        let mut files: Vec<_> = files.filter_map(|f| Some((f.metadata().ok()?.len(), f.file_name().to_string_lossy().chars().take(33).collect::<String>()))).collect();
        files.sort();
        println!("STEP   {stage}: {} changes of the ground in the log, {} digs made; the largest saved minutes, bytes stored: {:?}", times.len(), digs.len(), &files[files.len().saturating_sub(3)..]);
        let n = digs.len().min(times.len());
        let some: Vec<usize> = (0..n).filter(|i| i % 5 == 0 || i + 1 == n).collect();
        let (mut same, mut other) = (0, Vec::new());
        for i in some.iter().chain(some.iter().rev()) {
            let mut own: BTreeMap<(i64, i64), i64> = BTreeMap::new();
            own.extend(digs[..=*i].iter().flat_map(|(x, z, up)| under(*x, *z).into_iter().map(|at| (at, *up))));
            let got = archive::seek(&store, "", &header, times[*i] + 1_000);
            let differs = match &got {
                Err(e) => Some(format!("{}: {}", e.name, e.detail)),
                Ok(got) => match got.state.nodes[&self.w.ground].fields.get(&F_TILES) {
                    Some(Value::Array(rows)) => {
                        let off = rows.iter().filter(|r| {
                            let Value::Array(r) = r else { return true };
                            let n = |v: &Value| match v { Value::Uint(n) => *n as i64, Value::Nint(n) => -1 - *n as i64, _ => i64::MIN };
                            let (x, z) = (n(&r[0]), n(&r[1]));
                            r[2] != Value::Bytes(heights(x, z, own.get(&(x, z)).copied().unwrap_or(0)))
                        });
                        let off = off.count();
                        (off > 0 || rows.len() != 256).then(|| format!("{off} of {} tiles", rows.len()))
                    }
                    _ => Some("no tiles".into()),
                },
            };
            match differs {
                None => same += 1,
                Some(d) => other.push(format!("dig {i}: {d}")),
            }
        }
        println!("STEP   {stage}: the saved history gives the ground as it was dug at {same} moments, not at {}: {:?}", other.len(), &other[..other.len().min(6)]);
    }
}

/// The tiles under a dig whose first is at `x`, `z`: `WIDE` by `WIDE`, those that are there and hold no things.
fn under(x: i64, z: i64) -> Vec<(i64, i64)> {
    let wide = std::env::var("WIDE").ok().and_then(|s| s.parse::<i64>().ok()).unwrap_or(1);
    let half = std::env::var("SIDE").ok().and_then(|s| s.parse::<i64>().ok()).unwrap_or(20) / 2;
    let all = (x..x + wide).flat_map(|x| (z..z + wide).map(move |z| (x, z)));
    all.filter(|(x, z)| *x < half && *z < half && (x.abs() >= 4 || z.abs() >= 4)).collect()
}
