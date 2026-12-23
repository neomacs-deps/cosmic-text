use super::{FontSystem, WeightAxis, WeightAxisLookup};
use crate::Attrs;
use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec;
use core::sync::atomic::{AtomicUsize, Ordering};

static INTER_VARIABLE: &[u8] = include_bytes!("../../fonts/InterVariable.ttf");
static INTER_REGULAR: &[u8] = include_bytes!("../../fonts/Inter-Regular.ttf");

#[test]
fn a_fixed_face_is_as_far_as_its_own_weight() {
    assert_eq!(WeightAxis::Fixed.weight_diff(700, 400), 300);
}

#[test]
fn a_weight_inside_the_axis_is_an_exact_match() {
    let axis = WeightAxis::Variable { min: 100, max: 900 };
    assert_eq!(axis.weight_diff(700, 400), 0);
}

#[test]
fn a_weight_below_the_axis_is_as_far_as_its_lower_bound() {
    let axis = WeightAxis::Variable { min: 200, max: 900 };
    assert_eq!(axis.weight_diff(100, 400), 100);
}

#[test]
fn a_weight_above_the_axis_is_as_far_as_its_upper_bound() {
    let axis = WeightAxis::Variable { min: 200, max: 900 };
    assert_eq!(axis.weight_diff(950, 400), 50);
}

#[test]
fn the_axis_is_read_from_the_face_s_wght_axis() {
    assert_eq!(
        WeightAxis::of_face_data(INTER_VARIABLE, 0),
        WeightAxis::Variable { min: 100, max: 900 }
    );
    assert_eq!(
        WeightAxis::of_face_data(INTER_REGULAR, 0),
        WeightAxis::Fixed
    );
    assert_eq!(
        WeightAxis::of_face_data(b"not a font", 0),
        WeightAxis::Fixed
    );
}

/// Font data that counts how often it is read.
struct CountedData {
    bytes: &'static [u8],
    reads: AtomicUsize,
}

impl AsRef<[u8]> for CountedData {
    fn as_ref(&self) -> &[u8] {
        self.reads.fetch_add(1, Ordering::Relaxed);
        self.bytes
    }
}

/// A font system over one face, Regular by its metadata, backed by `bytes`.
fn one_face_system(bytes: &'static [u8]) -> (FontSystem, fontdb::ID, Arc<CountedData>) {
    let data = Arc::new(CountedData {
        bytes,
        reads: AtomicUsize::new(0),
    });
    let mut db = fontdb::Database::new();
    let id = db.push_face_info(fontdb::FaceInfo {
        id: fontdb::ID::dummy(),
        source: fontdb::Source::Binary(data.clone()),
        index: 0,
        families: vec![("Probe".to_string(), fontdb::Language::English_UnitedStates)],
        post_script_name: "Probe-Regular".to_string(),
        style: fontdb::Style::Normal,
        weight: fontdb::Weight::NORMAL,
        stretch: fontdb::Stretch::Normal,
        monospaced: false,
    });
    let system = FontSystem::new_with_locale_and_db("en-US".to_string(), db);
    (system, id, data)
}

fn bold_weight_diff(system: &mut FontSystem, id: fontdb::ID) -> u16 {
    let matches = system.get_font_matches(&Attrs::new().weight(fontdb::Weight::BOLD));
    matches
        .iter()
        .find(|key| key.id == id)
        .expect("the face is a match candidate")
        .font_weight_diff
}

/// Answers one face's axis.
struct OneFace(fontdb::ID, WeightAxis);

impl WeightAxisLookup for OneFace {
    fn weight_axis(&self, id: fontdb::ID) -> Option<WeightAxis> {
        (id == self.0).then_some(self.1)
    }
}

#[test]
fn a_known_axis_is_used_without_reading_the_face() {
    // The static face's data says Fixed; the lookup's answer must win, and
    // the data must not be read for it.
    let (mut system, id, data) = one_face_system(INTER_REGULAR);
    system.set_weight_axis_lookup(Arc::new(OneFace(
        id,
        WeightAxis::Variable { min: 100, max: 900 },
    )));
    assert_eq!(bold_weight_diff(&mut system, id), 0);
    assert_eq!(data.reads.load(Ordering::Relaxed), 0);
}

#[test]
fn a_face_the_lookup_does_not_know_is_read() {
    let (mut system, id, data) = one_face_system(INTER_VARIABLE);
    system.set_weight_axis_lookup(Arc::new(OneFace(fontdb::ID::dummy(), WeightAxis::Fixed)));
    assert_eq!(
        bold_weight_diff(&mut system, id),
        0,
        "read as Variable 100..=900"
    );
    assert!(data.reads.load(Ordering::Relaxed) > 0);
}

#[test]
fn without_a_lookup_every_face_is_read_once() {
    let (mut system, id, data) = one_face_system(INTER_VARIABLE);
    assert_eq!(bold_weight_diff(&mut system, id), 0);
    let reads = data.reads.load(Ordering::Relaxed);
    assert!(reads > 0);
    // A second ranking, for another weight, uses the cached axis.
    let _ = system.get_font_matches(&Attrs::new().weight(fontdb::Weight::LIGHT));
    assert_eq!(data.reads.load(Ordering::Relaxed), reads);
}
