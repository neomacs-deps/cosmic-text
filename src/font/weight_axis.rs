// SPDX-License-Identifier: MIT OR Apache-2.0

//! A face's `wght` variation axis, as weight matching sees it.

use skrifa::{MetadataProvider, Tag};

/// The weights a face can be drawn at, as far as weight matching is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeightAxis {
    /// No `wght` axis: the face is drawn only at its own weight. Data that
    /// cannot be parsed as a font counts as this too.
    Fixed,
    /// A `wght` axis spanning `min..=max`.
    Variable { min: u16, max: u16 },
}

impl WeightAxis {
    /// Read the axis from a face's font data.
    pub fn of_face_data(font_data: &[u8], face_index: u32) -> Self {
        let Ok(font) = skrifa::FontRef::from_index(font_data, face_index) else {
            return Self::Fixed;
        };
        let Some(axis) = font.axes().get_by_tag(Tag::new(b"wght")) else {
            return Self::Fixed;
        };
        let min = axis.min_value().round().clamp(1.0, 1000.0) as u16;
        let max = axis.max_value().round().clamp(1.0, 1000.0) as u16;
        Self::Variable {
            min: min.min(max),
            max: min.max(max),
        }
    }

    /// How far `requested` is from what this face can draw. `face_weight` is
    /// the face's own weight, the only one a [`WeightAxis::Fixed`] face has.
    pub fn weight_diff(self, requested: u16, face_weight: u16) -> u16 {
        match self {
            Self::Fixed => requested.abs_diff(face_weight),
            Self::Variable { min, .. } if requested < min => min - requested,
            Self::Variable { max, .. } if requested > max => requested - max,
            Self::Variable { .. } => 0,
        }
    }
}

/// Knows faces' weight axes without reading their font data.
///
/// [`crate::FontSystem::get_font_matches`] ranks every face in the database by
/// weight distance. A face whose axis is not known yet has its font data read,
/// which for a file-backed face opens, maps and parses that file. An owner that
/// already knows the axes, for example because it read them once for a database
/// that several font systems copy, answers them here instead.
pub trait WeightAxisLookup: Send + Sync {
    /// The weight axis of face `id` in the font system's database, or `None`
    /// when this lookup does not know it.
    fn weight_axis(&self, id: fontdb::ID) -> Option<WeightAxis>;
}
