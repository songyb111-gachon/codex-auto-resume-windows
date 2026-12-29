/// A known failure in brand arithmetic, design data, or output encoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BrandError {
    InvalidValue,
    MissingKey,
    IndexOutOfBounds,
    MissingPathCommand,
    NotANumber,
    InfiniteInteger,
    ZeroDivisor,
    BinaryEncoding,
}

pub(crate) type Checked<T> = Result<T, BrandError>;

impl BrandError {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::InvalidValue | Self::NotANumber => "ValueError",
            Self::MissingKey => "KeyError",
            Self::IndexOutOfBounds => "IndexError",
            Self::MissingPathCommand => "AttributeError",
            Self::InfiniteInteger => "OverflowError",
            Self::ZeroDivisor => "ZeroDivisionError",
            Self::BinaryEncoding => "error",
        }
    }

    pub(crate) fn from_word(word: &'static str) -> Self {
        match word {
            "KeyError" => Self::MissingKey,
            "IndexError" => Self::IndexOutOfBounds,
            "AttributeError" => Self::MissingPathCommand,
            "OverflowError" => Self::InfiniteInteger,
            "ZeroDivisionError" => Self::ZeroDivisor,
            "error" => Self::BinaryEncoding,
            _ => Self::InvalidValue,
        }
    }
}

macro_rules! boundary {
    ($(#[$attr:meta])* $name:ident ($($arg:ident: $ty:ty),* $(,)?) -> $ret:ty = $checked:path) => {
        $(#[$attr])*
        pub fn $name($($arg: $ty),*) -> $crate::Py<$ret> {
            $checked($($arg),*).map_err($crate::BrandError::word)
        }
    };
}
pub(crate) use boundary;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{days, make_brand, tray_motion};

    #[test]
    fn checked_producers_distinguish_reading_and_arithmetic_failures() {
        assert_eq!(
            [
                days::path_points_checked("1 2", 1).err(),
                days::path_points_checked("M 1", 1).err(),
                days::scene_text_checked("invalid").err(),
                make_brand::mark_compose_checked(&[1], 1, 0, [0; 3]).err(),
                tray_motion::icon_level_colour_checked([0; 3], f64::NAN).err(),
                tray_motion::icon_level_colour_checked([0; 3], f64::INFINITY).err(),
                tray_motion::breath_level_checked(0.0, -0.0).err(),
            ],
            [
                Some(BrandError::MissingPathCommand),
                Some(BrandError::IndexOutOfBounds),
                Some(BrandError::MissingKey),
                Some(BrandError::IndexOutOfBounds),
                Some(BrandError::NotANumber),
                Some(BrandError::InfiniteInteger),
                Some(BrandError::ZeroDivisor),
            ]
        );
    }
}

pub(crate) mod days_boundary {
    use crate::{
        data::Num,
        days::{Band, Element, MarkShape, Points, Shape},
    };
    boundary!(path_points(path: &str, steps: i64) -> Vec<Points> = super::super::days::path_points_checked);
    boundary!(marks(look: &str) -> Vec<MarkShape> = super::super::days::marks_checked);
    boundary!(scene_elements(look: &str) -> &'static [Element] = super::super::days::scene_elements_checked);
    boundary!(mark_text(look: &str) -> String = super::super::days::mark_text_checked);
    boundary!(scene_text(look: &str) -> String = super::super::days::scene_text_checked);
    boundary!(speck_elements(look: &str) -> &'static [Element] = super::super::days::speck_elements_checked);
    boundary!(speck_reach(look: &str) -> &'static [(Num, Num)] = super::super::days::speck_reach_checked);
    boundary!(speck_frame(look: &str, milliseconds: f64, within: Option<(f64, f64)>) -> Vec<Shape> = super::super::days::speck_frame_checked);
    boundary!(day_band(look: &str, px: &dyn Fn(Num) -> Num, band: [Num; 4], words_end: Num,) -> Option<Band> = super::super::days::day_band_checked);
    boundary!(speck_text(look: &str) -> String = super::super::days::speck_text_checked);
    boundary!(element_at(element: &Element, seconds: f64) -> Shape = super::super::days::element_at_checked);
    boundary!(scene_frame(look: &str, milliseconds: f64) -> Vec<Shape> = super::super::days::scene_frame_checked);
}

pub(crate) mod make_brand_boundary {

    boundary!(mark_frames(size: i64) -> Vec<u8> = super::super::make_brand::mark_frames_checked);
    boundary!(mark_compose(data: &[u8], size: i64, position: i64, head: [i64; 3]) -> Vec<u8> = super::super::make_brand::mark_compose_checked);
    boundary!(render() -> String = super::super::make_brand::render_checked);
}

pub(crate) mod tray_motion_boundary {

    boundary!(icon_head_colour(state: Option<&str>) -> [i64; 3] = super::super::tray_motion::icon_head_colour_checked);
    boundary!(icon_level_colour(colour: [i64; 3], level: f64) -> [i64; 3] = super::super::tray_motion::icon_level_colour_checked);
    boundary!(breath_level(elapsed_ms: f64, cycle_ms: f64) -> i64 = super::super::tray_motion::breath_level_checked);
    boundary!(icon_turn(state: Option<&str>, elapsed_ms: f64) -> Option<f64> = super::super::tray_motion::icon_turn_checked);
    boundary!(icon_frame(state: Option<&str>, elapsed_ms: f64, reduced: bool, fine: i64,) -> (i64, i64) = super::super::tray_motion::icon_frame_checked);
    boundary!(icon_frame_ms(state: Option<&str>, elapsed_ms: f64, reduced: bool, fine: i64,) -> Option<i64> = super::super::tray_motion::icon_frame_ms_checked);
}
