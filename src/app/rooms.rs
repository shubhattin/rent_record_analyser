//! `/rooms`: rooms, renters and their documents. Everyone with access can look;
//! admins and adders manage (checked again in every shard and procedure).

use topcoat::{
  Result,
  context::Cx,
  router::{error::redirect, page},
  view::{View, view},
};

use crate::features::auth::{Gate, gate};
use crate::views::rooms::rooms_view;

#[page]
pub async fn rooms(cx: &Cx) -> Result<impl View> {
  let Gate::Allowed(viewer) = gate(cx).await? else {
    return Err(redirect("/login").into());
  };
  Ok(view! { rooms_view(viewer: viewer) })
}
