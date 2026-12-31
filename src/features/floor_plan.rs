//! The house drawing for the Plan view: each floor's outline and the boxes on
//! it, in feet from the floor's top-left corner. Rooms are matched to `rooms`
//! rows by code; everything else (bathrooms, kitchen, puja room, stairs, …) is
//! only drawn, never stored.
//!
//! Drafted in the floor-plan editor artifact and copied here; to change the
//! drawing, edit these numbers.

use topcoat::context::Cx;

use crate::tr;

/// What a box on the plan is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceKind {
  /// A room with a `rooms` row (`code`).
  Room,
  Bath,
  Wc,
  Kitchen,
  Puja,
  Stairs,
  Entrance,
  Open,
}

impl SpaceKind {
  /// The `plan_fixture` variant.
  pub fn slug(self) -> &'static str {
    match self {
      Self::Room => "room",
      Self::Bath => "bath",
      Self::Wc => "wc",
      Self::Kitchen => "kitchen",
      Self::Puja => "puja",
      Self::Stairs => "stairs",
      Self::Entrance => "entrance",
      Self::Open => "open",
    }
  }

  pub fn is_room(self) -> bool {
    self == Self::Room
  }
}

#[derive(Clone, Copy, Debug)]
pub struct Space {
  pub kind: SpaceKind,
  /// Room code for [`SpaceKind::Room`], else empty.
  pub code: &'static str,
  /// English text shown for fixtures (rooms show their code); Hindi names them by
  /// `kind`, see `plan_fixture`.
  pub label: &'static str,
  pub x: f32,
  pub y: f32,
  pub w: f32,
  pub h: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Floor {
  /// First digit of the room codes on this floor.
  pub digit: char,
  /// Outline in feet.
  pub width: f32,
  pub depth: f32,
  pub spaces: &'static [Space],
}

const fn room(code: &'static str, x: f32, y: f32, w: f32, h: f32) -> Space {
  Space {
    kind: SpaceKind::Room,
    code,
    label: "",
    x,
    y,
    w,
    h,
  }
}

const fn fixture(kind: SpaceKind, label: &'static str, x: f32, y: f32, w: f32, h: f32) -> Space {
  Space {
    kind,
    code: "",
    label,
    x,
    y,
    w,
    h,
  }
}

pub const FLOORS: [Floor; 2] = [
  Floor {
    digit: '0',
    width: 30.0,
    depth: 40.0,
    spaces: &[
      room("03", 0.0, 0.0, 11.0, 8.0),
      room("04", 11.0, 0.0, 8.0, 8.0),
      room("05", 19.0, 0.0, 11.0, 6.0),
      fixture(SpaceKind::Wc, "WC", 25.0, 6.0, 5.0, 3.0),
      fixture(SpaceKind::Bath, "Bath", 0.0, 8.0, 5.0, 5.0),
      room("02", 0.0, 13.0, 9.0, 12.0),
      room("01", 0.0, 25.0, 10.0, 11.0),
      room("06", 21.0, 9.0, 9.0, 14.0),
      room("07", 21.0, 23.0, 9.0, 11.0),
      fixture(SpaceKind::Stairs, "Stairs", 16.0, 25.0, 4.5, 10.0),
      fixture(SpaceKind::Entrance, "Entrance", 11.0, 36.0, 6.0, 4.0),
    ],
  },
  Floor {
    digit: '1',
    width: 30.0,
    depth: 40.0,
    spaces: &[
      fixture(SpaceKind::Puja, "Puja", 1.0, 0.0, 8.0, 7.0),
      room("13", 1.0, 7.0, 9.5, 12.0),
      room("12", 1.0, 19.0, 10.0, 8.0),
      room("11", 1.0, 27.0, 10.0, 13.0),
      fixture(SpaceKind::Kitchen, "Kitchen", 13.0, 0.0, 5.0, 9.0),
      fixture(SpaceKind::Bath, "Bath", 13.5, 9.0, 4.5, 6.0),
      room("14", 18.0, 0.0, 12.0, 7.0),
      fixture(SpaceKind::Wc, "W/C", 23.0, 7.0, 7.0, 5.5),
      room("15", 21.0, 12.5, 9.0, 12.5),
      room("16", 22.0, 25.0, 8.0, 13.0),
      fixture(SpaceKind::Stairs, "Stairs", 13.0, 27.0, 4.0, 10.0),
    ],
  },
];

/// `"Ground floor"` for a code starting with `0`, `"Floor 2"` for `2…`.
pub fn floor_name(cx: &Cx, code: &str) -> String {
  let floor = code.chars().next().and_then(|c| c.to_digit(10));
  tr!(cx, plan_floor, floor: floor.unwrap_or(0))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn spaces_fit_their_floor_and_codes_match_it() {
    let mut codes = Vec::new();
    for floor in FLOORS {
      for s in floor.spaces {
        assert!(s.w > 0.0 && s.h > 0.0, "{s:?}");
        assert!(s.x >= 0.0 && s.y >= 0.0, "{s:?}");
        assert!(s.x + s.w <= floor.width + 0.01, "{s:?}");
        assert!(s.y + s.h <= floor.depth + 0.01, "{s:?}");
        if s.kind.is_room() {
          assert!(s.code.starts_with(floor.digit), "{s:?}");
          codes.push(s.code);
        }
      }
    }
    let total = codes.len();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), total, "duplicate room code");
  }

  #[test]
  fn floor_names() {
    use crate::features::lang::{Lang, plain, test_cx};
    let cx = &test_cx(Lang::En);
    assert_eq!(floor_name(cx, "03"), "Ground floor");
    assert_eq!(floor_name(cx, "14"), "First floor");
    assert_eq!(plain(floor_name(cx, "21")), "Floor 2");
  }
}
