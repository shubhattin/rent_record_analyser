//! `/users`: manage who can use the app (admins only). Others go to `/` (or
//! `/login` without access).

use topcoat::{
  Result,
  context::Cx,
  router::{error::redirect, page},
  view::{View, view},
};

use crate::features::auth::{Gate, gate};
use crate::views::users::users_view;

#[page]
pub async fn users(cx: &Cx) -> Result<impl View> {
  let Gate::Allowed(viewer) = gate(cx).await? else {
    return Err(redirect("/login").into());
  };
  if !viewer.access.is_admin() {
    return Err(redirect("/").into());
  }
  Ok(view! { users_view(viewer: viewer) })
}
