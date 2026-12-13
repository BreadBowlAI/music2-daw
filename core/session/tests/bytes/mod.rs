//! What the tests of renders from bytes share (`from_bytes.rs`, `stream_bytes.rs`): the 15 songs
//! `e2e/baseline.sh` renders, each built natively as `m2 render` builds it, and every file they
//! read gathered as bytes, then deleted from the disk.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use m2_ir::Flat;
use m2_runtime::PackageSet;
use m2_runtime::files::Files;
use m2_song::{DataSet, Dependency, Manifest, Project};

/// The songs `e2e/baseline.sh` renders, whole and 6 s from 4 s in.
pub const SONGS: [&str; 15] = [
    "examples/arp",
    "examples/first-song",
    "examples/resample",
    "examples/sounds",
    "examples/sampler",
    "templates/starter",
    "templates/empty",
    "core/session/tests/fixtures/sampler-regions",
    "core/session/tests/fixtures/meters",
    "core/session/tests/fixtures/clip",
    "core/session/tests/fixtures/vocoder",
    "core/session/tests/fixtures/flanger",
    "core/session/tests/fixtures/grains",
    "core/session/tests/fixtures/pack-sampler",
    "core/session/tests/fixtures/pack-cut",
];

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The record's SHA-256 of each render, by its file name.
pub fn record() -> Vec<(String, String)> {
    let record = std::fs::read_to_string(repo().join("e2e/renders.sha256")).unwrap();
    record.lines().filter_map(|l| l.split_once("  ")).map(|(h, f)| (f.trim().to_string(), h.to_string())).collect()
}

/// Copy the folder `from` to `to`, every file read and written anew: the store's copies are
/// read-only, and these must go.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type().unwrap().is_dir() {
            copy(&src, &dst);
        } else {
            std::fs::write(&dst, std::fs::read(&src).unwrap()).unwrap();
        }
    }
}

/// Every file under `dir`, by its path, into `files`.
fn gather(dir: &Path, files: &mut Files) {
    for e in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
        match e.file_type().unwrap().is_dir() {
            true => gather(&e.path(), files),
            false => files.insert(e.path(), std::fs::read(e.path()).unwrap()),
        }
    }
}

/// A song as `m2 render` builds it: its graph, the data it plays, and the packs it was built with.
pub struct Built {
    pub song: &'static str,
    pub rate: u32,
    pub packs: Vec<(String, PathBuf)>,
    pub flat: Flat,
    pub data: DataSet,
}

/// The 15 songs built, and every file they read as bytes, under `root` (a folder named for `what`
/// and this process), which is deleted before this returns.
pub fn prepare(what: &str) -> (PathBuf, Arc<Files>, Vec<Built>) {
    prepare_only(what, &SONGS)
}

/// [`prepare`] of `songs` alone, some of [`SONGS`].
pub fn prepare_only(what: &str, songs: &[&'static str]) -> (PathBuf, Arc<Files>, Vec<Built>) {
    // Everything the renders read, in a folder of their own: std, a store of the packs music2
    // ships, and the songs.
    let root = std::env::temp_dir().join(format!("m2-{what}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    for (from, to) in [(repo().join("std"), "std"), (m2_song::pack::test_store(), "store")] {
        copy(&from, &root.join(to));
    }
    for &song in songs {
        copy(&repo().join(song), &root.join("songs").join(song));
        // A pack it plays from a folder (`{ path = "../packs/recorded" }`) comes with it, to where
        // that path finds it.
        let manifest = std::fs::read_to_string(repo().join(song).join("music2.toml")).unwrap();
        for dep in Manifest::read(&manifest).unwrap().dependencies.into_values() {
            if let Dependency::Path(p) = dep
                && !root.join("songs").join(song).join(&p.path).exists()
            {
                copy(&repo().join(song).join(&p.path), &root.join("songs").join(song).join(&p.path));
            }
        }
    }

    // Each song built as `m2 render` builds it. The web has these from the app (Part 2 renders
    // from the IR).
    let mut packages = PackageSet::default().with_store(root.join("store"));
    packages.load(&root.join("std")).unwrap();
    let built = songs
        .iter()
        .map(|&song| {
            let project = Project::open(&root.join("songs").join(song)).unwrap_or_else(|d| panic!("{song}: {d:?}"));
            let c = m2_session::compile(&project, &mut packages).unwrap_or_else(|d| panic!("{song}: {d:?}"));
            Built { song, rate: project.sample_rate(), packs: c.view.packs(), flat: c.flat.clone(), data: c.data.clone() }
        })
        .collect();

    // Their files gathered as bytes; then every one is deleted.
    let mut files = Files::new();
    gather(&root, &mut files);
    std::fs::remove_dir_all(&root).unwrap();
    (root, Arc::new(files), built)
}
