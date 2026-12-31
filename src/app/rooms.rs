//! `/rooms`: rooms, renters and their documents. Everyone with access can look;
//! admins and adders manage (checked again in every shard and procedure).
//!
//! `view`, `room` and `renter` in the URL pick what is open. A value that is
//! malformed or names nothing redirects to the same view without it.

use sea_orm::EntityTrait;
use topcoat::{
  Result,
  context::{Cx, context},
  router::{error::redirect, page, query_params},
  view::{View, view},
};

use crate::entities::{renters, rooms as rooms_entity};
use crate::features::auth::{Gate, gate};
use crate::features::rooms::valid_code;
use crate::state::AppState;
use crate::utils::db::db_error;
use crate::views::rooms::{MODES, rooms_view};

#[query_params]
pub struct RoomsQuery {
  /// One of [`MODES`].
  view: Option<String>,
  /// Selected room's code.
  room: Option<String>,
  /// Selected renter's id. Text, so that a malformed one can be told apart.
  renter: Option<String>,
}

/// Whether a looked-up row exists. A failed query counts as found: the panels
/// report database errors, and the link itself may be fine.
fn exists<T>(row: std::result::Result<Option<T>, sea_orm::DbErr>, action: &str) -> bool {
  match row {
    Ok(row) => row.is_some(),
    Err(e) => {
      db_error(action)(e);
      true
    }
  }
}

#[page]
pub async fn rooms(cx: &Cx) -> Result<impl View> {
  let Gate::Allowed(viewer) = gate(cx).await? else {
    return Err(redirect("/login").into());
  };
  let query = match query_params::<RoomsQuery>(cx) {
    Ok(q) => q,
    Err(_) => return Err(redirect("/rooms?view=plan").into()),
  };
  let view = query.view.as_deref().unwrap_or("plan");
  if !MODES.iter().any(|(mode, _, _)| *mode == view) {
    return Err(redirect("/rooms?view=plan").into());
  }
  let without_selection = format!("/rooms?view={view}");
  let db = &context::<AppState>(cx).db;

  let mut room = String::new();
  if let Some(raw) = query.room.as_deref() {
    let Some(code) = valid_code(raw) else {
      return Err(redirect(&without_selection).into());
    };
    let row = rooms_entity::Entity::find_by_id(code.clone()).one(db).await;
    if !exists(row, "look up room") {
      return Err(redirect(&without_selection).into());
    }
    room = code;
  }

  let mut renter = 0;
  if let Some(raw) = query.renter.as_deref() {
    let Some(id) = raw.parse::<i32>().ok().filter(|id| *id > 0) else {
      return Err(redirect(&without_selection).into());
    };
    let row = renters::Entity::find_by_id(id).one(db).await;
    if !exists(row, "look up renter") {
      return Err(redirect(&without_selection).into());
    }
    renter = id;
  }

  // `/rooms?renter=5` alone means that renter's profile.
  let mode = if query.view.is_none() && renter > 0 {
    "renters"
  } else {
    view
  };
  Ok(view! {
    rooms_view(
        viewer: viewer,
        initial_mode: mode,
        initial_room: &room,
        initial_renter: renter
    )
})
}
