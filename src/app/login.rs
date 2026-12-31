//! `/login`: sign-in for signed-out visitors, a "no access" screen for accounts
//! without a role here. Signed-in users with access go straight to `/`.

use topcoat::{
  Result,
  context::Cx,
  router::{error::redirect, page, query_params},
  view::{View, view},
};

use crate::components::auth_screens::{auth_shell, no_access, sign_in_card};
use crate::features::auth::{Gate, email_prefill, error_message, gate};

#[query_params]
pub struct LoginQuery {
  /// Sign-in error code from `/api/auth/*` redirects.
  error: Option<String>,
}

#[page]
pub async fn login(cx: &Cx) -> Result<impl View> {
  let gate = gate(cx).await?;
  if let Gate::Allowed(_) = gate {
    return Err(redirect("/").into());
  }
  let error = match query_params::<LoginQuery>(cx) {
    Ok(q) => q.error.as_deref().map(|code| error_message(cx, code)),
    Err(_) => None,
  };
  let email = email_prefill(cx);

  Ok(view! {
    auth_shell(
        match gate {
            Gate::NoAccess(user) => {
                no_access(user: user)
            }
            _ => {
                sign_in_card(error: error.as_deref(), email: &email)
            }
        }
    )
})
}
