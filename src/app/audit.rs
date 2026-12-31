//! `/audit`: the log of every change (admins only). Others go to `/` (or
//! `/login` without access). `?entity=` picks the filter; an unknown one goes to
//! `all`.

use topcoat::{
  Result,
  context::Cx,
  router::{error::redirect, page, query_params},
  view::{View, view},
};

use crate::features::audit::ENTITY_TYPES;
use crate::features::auth::{Gate, gate};
use crate::views::audit::audit_view;

#[query_params]
pub struct AuditQuery {
  /// A slug from [`ENTITY_TYPES`].
  entity: Option<String>,
}

#[page]
pub async fn audit(cx: &Cx) -> Result<impl View> {
  let Gate::Allowed(viewer) = gate(cx).await? else {
    return Err(redirect("/login").into());
  };
  if !viewer.access.is_admin() {
    return Err(redirect("/").into());
  }
  let entity = match query_params::<AuditQuery>(cx) {
    Ok(q) => q.entity.as_deref().unwrap_or("all"),
    Err(_) => return Err(redirect("/audit?entity=all").into()),
  };
  if !ENTITY_TYPES.iter().any(|(slug, _)| *slug == entity) {
    return Err(redirect("/audit?entity=all").into());
  }
  let initial_entity = entity.to_owned();
  Ok(view! { audit_view(viewer: viewer, initial_entity: initial_entity) })
}
