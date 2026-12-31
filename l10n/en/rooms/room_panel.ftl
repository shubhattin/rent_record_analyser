### Room panel and its dialogs (`views/rooms/room_panel.rs`).

room_load_failed = Couldn't load the room
room_pick_hint = Tap a room on the plan or in the list to see who lives there, its history and what you can change.
room_none = No such room
room_none_hint = This room doesn't exist (any more).
room_default_rent = Default { $rent }
room_default_rent_hint = Per month, filled in when you add a renter.
room_nobody = Nobody lives here now.
room_not_for_rent = Not for rent. Change that in Settings to add a renter.
room_settings = Settings
    .title = Room { $code } settings
    .text = Rooms not for rent (owner's use, store, …) are left out of the vacancy counts.
room_for_rent = For rent
room_still_occupied = People still live here: the room shows as occupied until they move out.
room_usage = Used as
    .placeholder = e.g. Store room, family use
    .hint = Shown on the plan when the room isn't rented.
room_updated = Room updated

## Stays.

stay_deposit = { $amount } deposit
stay_people = { $count ->
    [one] { $count } person
   *[other] { $count } people
}
stay_since = Since { $date }
stay_since_before = Since Before records
stay_summary = { $name } in room { $code } ({ $period })
# Follows the renter's name.
stay_in_room = { " " }in room { $code }
stay_earlier = Earlier
stay_actions = Stay actions
stay_edit = Edit stay
stay_updated = Stay updated
stay_from = From
    .hint = Empty = before records
stay_to = To
    .hint = Empty = still here
stay_billing_from = Billing from
    .hint = First month charged
stay_billing_until = Billing until
    .hint = Last month charged. Empty = still charged, or worked out from “To”.
stay_starting_rent = Starting rent
    .hint = Initial rent when stay began. Use 'Change rent' for future hikes.
stay_delete = Delete stay
    .title = Delete this stay?
    .text = . Use this for stays entered by mistake; to record someone leaving, use Move out.
stay_deleted = Stay deleted

## Add a renter to the room.

assign_title = Add a renter to room { $code }
assign_text = Pick someone already listed, or type a new name to add them.
assign_submit = Add to room
assign_existing = Existing renter
assign_search = Search by name, phone or room…
assign_no_room = No room
assign_no_match = No one matches. Try another name, or add a new renter.
assign_pick = Select a renter from the list
assign_start = Moved in on
    .hint = Leave empty if they lived here before records began.
assign_billing_start = Billing starts
    .hint = First month billed in this app (e.g. Dec 2026 for existing renters)

## Rent changes. The renter's name comes first; their rent now sits between
## `middle` and `after`.

stay_change_rent = Change rent
rent_change_text =
    .middle = { " " }pays{ " " }
    .after = { " " }for room { $code }. The new rent applies from the month you pick on; earlier months keep theirs.
rent_change_from = From month
rent_change_reason_hint = e.g. Yearly increase
rent_change_done = Rent changed
rent_change_remove =
    .title = Remove this rent change?
    .text = . The rent before it applies to those months again, which changes what they owe.
rent_change_removed = Rent change removed

## Move out / to another room. The texts follow the renter's name.

stay_move_out = Move out
move_out_text = { " " }leaves room { $code }. The stay is kept in the history.
move_out_last_day = Last day
move_out_last_billed = Last billed month
    .hint = Empty = the month of the last day, or the one before if that is the 1st.
move_out_done = Moved out
stay_transfer = Move to another room
transfer_text = { " " }leaves room { $code } that day and starts a new stay with the same deposit and people.
transfer_submit = Move
transfer_target = Room { $code } · { $state ->
    [vacant] vacant
   *[occupied] occupied ({ $count })
}
transfer_no_room = There is no other room for rent.
transfer_new_room = New room
transfer_day = Moving day
transfer_old_until = Old room billed until
    .hint = Empty = the month before the new room's first
transfer_new_from = New room billed from
    .hint = Empty = the month they move, or the first the old room isn't billed for
transfer_same_rent = Empty = same as now
transfer_done = Room changed
