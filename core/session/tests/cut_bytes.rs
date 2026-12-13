//! WEB-56: a recording given as only its first part, as a web bundle holds it (its cut), and read
//! further than that: each frame past the part reads as silence, a miss, told once as a fault
//! (`asset.cut`) while the song plays on live, and an offline render fails with it. From bytes, as
//! the web reads them.

// One song of the record's, built as the others are: the rest of what they share is theirs.
#[allow(dead_code)]
mod bytes;

use std::io::Cursor;
use std::sync::Arc;

use m2_runtime::decode::{self, Cut};
use m2_runtime::export::{Export, Length};
use m2_runtime::fault::{Code, Failed, Subject};
use m2_runtime::{BLOCK, CallbackStamp, Engine, PackageSet, Renderer, Transport};

const SONG: &str = "core/session/tests/fixtures/pack-sampler";
/// The first take of the soft note: its notes read all of its 2,880 frames.
const SOFT: &str = "@test/recorded:samples/soft-1.wav";

#[test]
fn a_miss_is_told_once_live_and_fails_an_offline_render() {
    let (root, files, built) = bytes::prepare_only("cut-bytes", &[SONG]);
    let b = &built[0];
    let path = b.data.asset_path(SOFT).unwrap();
    let whole = files.get(&path).unwrap().to_vec();
    let (h, _) = decode::load_bytes(Arc::from(whole.clone()), &path).unwrap();
    // Its first 100 frames, as a reach that is wrong would cut it.
    let (len, kept) = decode::cut(&whole, 100).unwrap().unwrap();
    assert_eq!(kept, 100);
    let mut given = (*files).clone();
    given.insert(path.clone(), whole[..len].to_vec());
    given.cut(path.clone(), Cut { frames: h.frames, rate: h.rate, channels: h.channels, kept });
    let mut set = PackageSet::default().with_files(Arc::new(given));
    set.load(&root.join("std")).unwrap();
    let view = set.view_of(&b.packs).unwrap();
    let seen = set.viewing(&view);

    // Live, as a page's Worker plays it (WEB-11): the song plays on to its end, every block, and
    // the miss is told once, by the sound that reads the file, though its notes read past the part
    // on many blocks.
    let mut r = Renderer::new_live(&b.flat, &b.data, &seen, b.rate).unwrap();
    r.set_strict(false);
    r.set_transport(Transport::new(0, true));
    let mut engine = Engine::filling(Box::new(r));
    let (mut frames, mut heard) = ([[0.0f32; 2]; BLOCK], 0.0f32);
    for _ in 0..(7 * b.rate as usize / BLOCK) {
        engine.process(
            &mut frames,
            &mut || None,
            &mut |gone| {
                drop(gone);
                Ok(())
            },
            CallbackStamp::default(),
        );
        heard = frames.iter().fold(heard, |m, f| m.max(f[0].abs()));
    }
    assert!(heard > 0.01, "the rest plays on: {heard}");
    let faults = engine.current().unwrap().faults().drain();
    assert_eq!(faults.len(), 1, "told once: {faults:?}");
    assert_eq!((faults[0].code, faults[0].code.diag()), (Code::Cut, "asset.cut"));
    let Subject::Asset { node, slot } = faults[0].subject else { panic!("{:?}", faults[0]) };
    assert_eq!(m2_runtime::audio::assets_of(&b.flat.nodes[node as usize])[slot as usize], SOFT, "the file named");

    // Offline: the render fails with it (RENDER-1).
    let e = Export::new(&b.flat, &b.data, &seen, b.rate, 0.0, Length::Song).and_then(|e| e.write(Cursor::new(vec![]), |_| {})).unwrap_err();
    let failed = e.downcast_ref::<Failed>().unwrap_or_else(|| panic!("a fault stopped it: {e:#}"));
    assert_eq!((failed.fault.code, failed.fault.subject), (Code::Cut, faults[0].subject));
}
