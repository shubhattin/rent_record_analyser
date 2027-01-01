### Top bar (`components/app_header.rs`): links, language and theme menus,
### account popover.

header_ledger = Ledger
header_rooms = Rooms
# Shown in both languages, so it is readable whatever the page is in.
header_language = Language · भाषा
header_theme = Toggle theme
theme_option = { $theme ->
    [light] Light
    [dark] Dark
   *[system] System
}
header_account = Account menu
header_access = Access
header_manage_users = Manage users
header_audit_logs = Audit logs
header_sign_out = Sign out

## The user's own profile, in the account popover (`components/account_menu.rs`).

account_edit_name = Edit name
account_name = Name
account_from_google = Copy from Google
account_photo = Photo
account_page = Account settings
account_sign_in_again = Sign in with Google again
account_name_saved = Name updated.
# `$field` is `image` or `name`, here and below.
account_synced = { $field ->
    [image] Photo copied from Google.
   *[name] Name copied from Google.
}
account_err_name_empty = Enter a name.
account_err_name_long = Use at most { $max } characters.
account_err_sign_in_again = Google asks you to sign in again before it shares your profile.
account_err_not_connected = Google isn't connected to this account. Connect it in account settings.
account_err_no_field = { $field ->
    [image] Your Google account has no photo.
   *[name] Your Google account has no name.
}
