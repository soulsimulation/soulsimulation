//! W17: a protected local fence wins during an outage without blocking another world's valid pin cache.
use directoryd::directory::store::{Memory, Store, When};
use replica::ids::{Id, Scope};
use supervisor::{From, World, archive_guard, pin, set_pin};

#[test]
fn w17_fence_permissions_identity_and_outage_preserve_other_world_launch() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.local");
    std::fs::create_dir_all(&root).unwrap();
    let dir = root.join(format!("w17-supervisor-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let fences = dir.join("fences");
    std::fs::create_dir(&fences).unwrap();
    let store = Memory::default();
    let a = World {
        lineage: [3; 16],
        zone: Id::new(Scope([4; 16]), 0).unwrap(),
    };
    let b = World {
        lineage: [5; 16],
        zone: a.zone,
    };
    let build = replica::ids::Hash::of(replica::ids::Purpose::Fixture, b"archive-world").to_bytes();
    set_pin(&store, &a, &build).unwrap();
    set_pin(&store, &b, &build).unwrap();
    pin(&store, &dir, &a).unwrap();
    pin(&store, &dir, &b).unwrap();
    assert!(archive_guard(&store, &fences, &a).is_ok());
    let file = fences.join(a.name());
    let bytes = format!(
        "{{\"format\":\"souls/archive-fence/1\",\"instance\":\"{}\",\"request\":\"{}\"}}",
        a.name(),
        "a".repeat(64)
    );
    std::fs::write(&file, bytes).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&fences, std::fs::Permissions::from_mode(0o750)).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();
    assert_eq!(
        std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o640
    );
    store.set_reachable(false);
    assert_eq!(
        archive_guard(&store, &fences, &a),
        Err("world-archived".into())
    );
    assert!(archive_guard(&store, &fences, &b).is_ok());
    assert_eq!(pin(&store, &dir, &b).unwrap().1, From::Cache);
    std::fs::write(&file, b"not a valid fence").unwrap();
    assert_eq!(
        archive_guard(&store, &fences, &a),
        Err("archive-fence-invalid".into())
    );
    store.set_reachable(true);
    std::fs::remove_file(&file).unwrap();
    store
        .put("world-list", b"not a list", When::Absent)
        .unwrap();
    assert_eq!(
        archive_guard(&store, &fences, &a),
        Err("list-not-a-list".into())
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// #8083: a refusal of `archive-state archive` is an answer by name, and only its two forms are taken.
#[test]
fn i8083_the_archive_line_answers_a_refusal_by_name() {
    let root = std::env::temp_dir().join(format!("supervisor-i8083-{}", std::process::id()));
    std::fs::create_dir_all(root.join("directory")).unwrap();
    let run = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_supervisor"))
            .args(["archive-state", "archive"])
            .args(args)
            .env_clear()
            .env("WORLDS_ROOT", &root)
            .output()
            .unwrap();
        (
            out.status.code(),
            String::from_utf8(out.stdout).unwrap().trim().to_owned(),
        )
    };
    let missing = r#"{"detail":"world not found","refused":"world-missing"}"#.to_owned();
    assert_eq!(run(&["garden"]), (Some(0), missing.clone()));
    assert_eq!(run(&["garden", "garden", "0"]), (Some(0), missing));
    for bad in [&["garden", "garden"][..], &["garden", "garden", "some"]] {
        assert_eq!(run(bad), (Some(2), String::new()));
    }
    std::fs::remove_dir_all(&root).unwrap();
}

/// A machine of its own for the built `supervisor launch`: a folder store, one pinned world whose build says it started,
/// and a folder of fences.
struct Machine {
    root: std::path::PathBuf,
    world: World,
}

impl Machine {
    fn new(case: &str) -> Machine {
        let root = std::env::temp_dir().join(format!("supervisor-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let world = World {
            lineage: [7; 16],
            zone: Id::new(Scope([8; 16]), 1).unwrap(),
        };
        let bytes = b"#!/bin/sh\necho started \"$@\"\n";
        let build = supervisor::build_hash(bytes);
        let path = supervisor::build_path(&root, &build);
        std::fs::create_dir_all(root.join("fences")).unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Copied by another program: a file this process had open for writing could not be run while another test
        // starts one ("text file busy").
        let script = root.join("script");
        std::fs::write(&script, bytes).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let copied = std::process::Command::new("cp")
            .args([&script, &path])
            .status();
        assert!(copied.unwrap().success());
        let m = Machine { root, world };
        std::fs::create_dir_all(supervisor::world_folder(&m.root, &world)).unwrap();
        set_pin(m.store(), &world, &build).unwrap();
        m
    }

    fn store(&self) -> supervisor::folder::Folder {
        supervisor::folder::Folder::new(self.root.join("directory"))
    }

    fn list(&self, bytes: &[u8]) {
        let was = self.store().get("world-list").unwrap().map(|o| o.etag);
        let when = was.as_deref().map_or(When::Absent, When::Is);
        self.store().put("world-list", bytes, when).unwrap();
    }

    /// The world's own row in the list, with `more` fields, and its name record.
    fn row(&self, more: &str) {
        use directoryd::accounts::principal_text;
        use replica::encode::to_hex;
        let creator = Id::new(Scope([9; 16]), 0).unwrap();
        let record = directoryd::worlds::create::NameRecord {
            name: "garden".into(),
            lineage: self.world.lineage,
            zone: self.world.zone,
            creator,
            source: [1; 16],
        };
        let key = directoryd::worlds::create::NameRecord::key("garden");
        if self.store().get(&key).unwrap().is_none() {
            let bytes = record.to_bytes().unwrap();
            self.store().put(&key, &bytes, When::Absent).unwrap();
        }
        let (lineage, zone) = (to_hex(&self.world.lineage), principal_text(self.world.zone));
        let creator = principal_text(creator);
        self.list(
            format!(
                r#"{{"worlds":[{{"name":"garden","lineage":"{lineage}","zone":"{zone}","creator":"{creator}"{more}}}]}}"#
            )
            .as_bytes(),
        );
    }

    fn launched(&self, env: &[(&str, &str)]) -> std::process::Output {
        std::process::Command::new(env!("CARGO_BIN_EXE_supervisor"))
            .args(["launch", &self.world.name()])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("WORLDS_ROOT", &self.root)
            .env("SOULS_ARCHIVE_FENCES", self.root.join("fences"))
            .envs(env.iter().copied())
            .output()
            .unwrap()
    }

    /// `launch <world>`: its exit code, whether the world's build ran, and what the journal has.
    fn launch(&self, env: &[(&str, &str)]) -> (Option<i32>, bool, String) {
        let out = self.launched(env);
        let ran = String::from_utf8_lossy(&out.stdout).contains("started");
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.code(), ran, said)
    }

    fn starts(&self) {
        let (code, ran, said) = self.launch(&[]);
        assert_eq!((code, ran), (Some(0), true), "{said}");
    }

    /// Nothing ran, the unit tries again (any code but 75 and 76), and the journal names the `reason`.
    fn waits(&self, env: &[(&str, &str)], reason: &str) {
        let (code, ran, said) = self.launch(env);
        assert!(!ran, "{said}");
        assert!(
            code.is_some_and(|c| ![0, 75, 76].contains(&c)),
            "exit {code:?}: {said}"
        );
        assert!(said.contains(reason), "{said}");
    }

    /// Nothing ran and the unit does not try again.
    fn held(&self, env: &[(&str, &str)], reason: &str) {
        let (code, ran, said) = self.launch(env);
        assert_eq!((code, ran), (Some(76), false), "{said}");
        assert!(said.contains(&format!("held: archive: {reason}")), "{said}");
    }

    fn fence(&self) -> std::path::PathBuf {
        self.root.join("fences").join(self.world.name())
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// #10895: a world on a hosting machine never runs a rule of its own, whatever its folder brings along: its server is
/// started without `--addons`, the one word that lets a world have one (`worldd::addons`).
#[test]
fn a_launched_world_is_not_started_for_rules_its_folder_brings_along() {
    let m = Machine::new("rules");
    m.row("");
    let world = supervisor::world_folder(&m.root, &m.world);
    std::fs::create_dir_all(world.join("addons")).unwrap();
    std::fs::write(world.join("addons/1220.wasm"), b"a rule").unwrap();
    let meta = r#"{"format":"souls/world/1","addons":{"weather":{"name":"rain","module":"1220"}}}"#;
    std::fs::write(world.join("world.json"), meta).unwrap();
    let out = m.launched(&[("SOULS_SLEEP", "1")]);
    let out = String::from_utf8(out.stdout).unwrap();
    let line = out
        .lines()
        .find(|l| l.starts_with("started "))
        .expect("it ran");
    let words: Vec<&str> = line.split(' ').collect();
    assert_eq!(words[1..3], ["serve", "--dir"], "{line}");
    assert!(!words.iter().any(|w| w.contains("addon")), "{line}");
}

const ARCHIVED: &str = r#","_archive":{"state":"archived"}"#;

#[test]
fn a_start_outlasts_a_world_list_that_does_not_read() {
    let m = Machine::new("list");
    m.starts();
    for bad in [&b"not a list"[..], b"{}", b""] {
        m.list(bad);
        m.waits(&[], "list-not-a-list");
    }
    m.row("");
    m.starts();
}

/// The row of a world whose accepted handoff is being finished names no owner yet; it still says whether it is archived.
#[test]
fn a_start_goes_on_while_the_world_is_handed_over() {
    use directoryd::accounts::principal_text;
    let m = Machine::new("handover");
    let (from, to) = (
        principal_text(Id::new(Scope([9; 16]), 0).unwrap()),
        principal_text(Id::new(Scope([10; 16]), 0).unwrap()),
    );
    let hash = "a".repeat(64);
    let pending = format!(
        r#","_handoff_pending":{{"hash":"{hash}","account":"recipient","creator":"{to}","from":"{from}","generation":1}}"#
    );
    m.row(&pending);
    let listed = directoryd::worlds::list::archive::get(&m.store(), "garden");
    assert_eq!(listed.unwrap_err().name, "archive-handoff-pending");
    m.starts();
    // The guard still names it: a release leaves a world whose handover is pending as it is.
    let guard = || archive_guard(m.store(), &m.root.join("fences"), &m.world);
    assert_eq!(guard(), Err("archive-handoff-pending".into()));
    m.row(&format!("{pending}{ARCHIVED}"));
    assert_eq!(guard(), Err("world-archived".into()));
    m.held(&[], "world-archived");
    m.row("");
    m.starts();
}

#[test]
fn a_start_outlasts_wrong_settings_of_the_store() {
    let m = Machine::new("settings");
    let wrong = [("DIRECTORY_STORE_ENDPOINT", "nowhere")];
    m.waits(&wrong, "store-settings");
    m.starts();
    // This machine's fence needs no store.
    std::fs::write(m.fence(), b"not a valid fence").unwrap();
    m.held(&wrong, "archive-fence-invalid");
}

#[test]
fn a_start_outlasts_a_generation_file_that_cannot_be_read() {
    let m = Machine::new("generation");
    // A folder in its place: no user can read it as a file.
    let file = supervisor::world_folder(&m.root, &m.world).join(supervisor::GENERATION_FILE);
    std::fs::create_dir(&file).unwrap();
    m.waits(&[], "generation-unreadable");
    std::fs::remove_dir(&file).unwrap();
    m.starts();
}

/// What must stay: an archived world is held whatever else is wrong, and starts under no trouble.
#[test]
fn an_archived_world_never_starts() {
    let m = Machine::new("archived");
    let generation = supervisor::world_folder(&m.root, &m.world).join(supervisor::GENERATION_FILE);
    // By its row alone, before any fence is set (#7677).
    for state in ["archiving", "archived"] {
        let request = "b".repeat(64);
        let creator = directoryd::accounts::principal_text(Id::new(Scope([9; 16]), 0).unwrap());
        m.row(&format!(
            r#","_archive":{{"state":"{state}","action":"archive","request":"{request}","generation":1,"creator":"{creator}","creator_generation":0}}"#
        ));
        m.held(&[], "world-archived");
        std::fs::create_dir(&generation).unwrap();
        m.held(&[], "world-archived");
        std::fs::remove_dir(&generation).unwrap();
    }
    // By a row that does not read whole: not known, so nothing starts.
    m.row(ARCHIVED);
    m.waits(&[], "archive-state-invalid");
    // By its fence alone, whatever the list and the settings.
    let fence = format!(
        r#"{{"format":"souls/archive-fence/1","instance":"{}","request":"{}"}}"#,
        m.world.name(),
        "a".repeat(64)
    );
    std::fs::write(m.fence(), fence).unwrap();
    m.row("");
    m.held(&[], "world-archived");
    m.list(b"not a list");
    m.held(&[], "world-archived");
    m.held(&[("DIRECTORY_STORE_ENDPOINT", "nowhere")], "world-archived");
    // Fences that cannot be looked at: not known, so nothing starts.
    m.row("");
    std::fs::remove_dir_all(m.root.join("fences")).unwrap();
    std::fs::write(m.root.join("fences"), b"no folder").unwrap();
    m.waits(&[], "archive-fence-unreadable");
}
