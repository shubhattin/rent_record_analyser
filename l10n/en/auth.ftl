### Sign-in and "no access" screens (`components/auth_screens.rs`,
### `features/auth.rs`).

auth_google = Continue with Google
auth_no_access = No access yet
    .before = Signed in as
    .after = has no access here.
auth_switch_account = Sign in with another account
# `$text` is the auth server's error code as words.
auth_error = { $kind ->
    [access_denied] Sign-in was cancelled.
   *[other] Sign-in failed ({ $text }). Please try again.
}
auth_err_signed_out = Signed out.
auth_err_unreachable = Couldn't reach the auth server, try again.
