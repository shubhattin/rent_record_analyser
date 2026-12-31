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
