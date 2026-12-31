### Users page (`views/users.rs`).

users_title = Users
users_intro = Access for people who aren't admins. Adders can add rent (admins approve it); viewers can only look. You can also let individual adders record rent they withheld.
users_with_access = { $count } of { $total } with access
users_load_failed = Couldn't load users
users_empty = No users
users_empty_hint = Nobody besides admins has access yet.
users_user = User
users_since = Since
users_unknown = Unknown user
users_no_username = No username
users_can_withhold = Can withhold
users_row_actions = User actions
users_set_access = Set access

## Change access. The name and the new role sit between the pieces.

users_change_title = Change access?
users_change_text =
    .before = Set{ " " }
    .middle = { " " }to{ " " }
    .after = . It applies on their next page load.
users_changed = Access updated
users_change_failed = Could not change access

## Withholding. `text` follows the user's name.

users_withhold_on = Allow withholding
    .title = Allow withholding?
    .text = { " " }will be able to record collected rent they kept back and see their own held balance (admins record handovers).
users_withhold_off = Revoke withholding
    .title = Revoke withholding?
    .text = { " " }will no longer be able to record withheld rent or see their own held balance. They stay an adder, and existing entries are kept.
users_withhold_when = { " " }It takes effect immediately (their page updates on reload).
users_withhold_changed = Withholding updated
users_withhold_failed = Could not change withholding

## Remove. `text` follows the user's name.

users_remove = Remove from list
    .title = Remove from the list?
    .text = { " " }loses access and leaves this list. Records they added stay. You can add them again later.
users_removed = User removed
users_remove_failed = Could not remove

## Add: search, then confirm.

users_add = Add user
    .title = Add a user
    .text = Search everyone who has signed in to the auth server. Admins and people already listed aren't shown.
users_search = Search users
    .placeholder = Name, email or username
users_search_failed = Couldn't search users
users_none_found = No users found
users_none_left = Everyone else already has access or is an admin.
users_no_match = No one else matches “{ $text }”.
users_range = { $first }–{ $last } of { $total }
users_previous_page = Previous page
users_next_page = Next page
users_give_title = Give access?
users_access_level = Access level
users_role_hint = { $role ->
    [adder] Can view and add rent; additions wait for an admin's approval.
   *[viewer] Can only view records.
}
users_added = User added
users_add_failed = Could not add
users_err_not_addable = This user can't be added.
