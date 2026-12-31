### Sign-in and "no access" screens (`components/auth_screens.rs`,
### `features/auth.rs`).

auth_google = Continue with Google
auth_or = or
auth_identifier = Email or username
auth_password = Password
auth_signing_in = Signing in…
auth_sign_in = Sign in
auth_no_access = No access yet
    .before = Signed in as
    .after = has no access here.
auth_switch_account = Sign in with another account
# `$kind` groups the auth server's error codes; `$text` is the code as words.
# The screen capitalizes the first letter.
auth_error = { $kind ->
    [too_many_attempts] too many attempts. Wait 10 seconds and try again.
   *[other] { $text }
}
auth_err_signed_out = Signed out.
auth_err_unreachable = Couldn't reach the auth server, try again.
