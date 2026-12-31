### Rooms, renters, stays and documents: validation and toasts from
### `features/rooms.rs`.

## Field names in errors. Their case follows where English puts them in the
## sentence.

rooms_field = { $what ->
    [usage] Use
    [notes] Notes
    [default_rent] Default rent
    [monthly_rent] Monthly rent
    [deposit] Deposit
    [start_date] start date
    [billing_start] billing start month
    [end_date] end date
    [billing_end] billing end month
    [move_out] move-out date
    [last_billed] last billed month
    [moving_date] moving date
    [old_room_end] last month billed for the old room
    [new_room_start] first month billed for the new room
    [effective_month] effective month
    [new_rent] New monthly rent
    [reason] Reason
    [month] month
    [override_rent] Override rent
    [adjustment_amount] Adjustment amount
    [dob] date of birth
    [address] Address
    [opening_balance] Opening balance
    [phone_label] Phone label
    [name] Name
    [number] Number
    [rent] Rent
   *[date] date
}
rooms_err_too_long = { rooms_field } is too long (at most { $max } characters)
rooms_err_invalid = Enter a valid { rooms_field }
rooms_err_required = Enter the { rooms_field }
rooms_err_money_whole = { rooms_field } must be a whole number of rupees
rooms_err_money_range = { rooms_field } must be between { $min } and { $max }
rooms_err_money_zero = { rooms_field } cannot be ₹0
rooms_err_occupants_whole = Occupants must be a whole number
rooms_err_occupants_range = Occupants must be between 1 and { $max }
rooms_err_phone = Enter a valid phone number
rooms_err_phone_required = Enter a phone number
rooms_err_name = Enter the renter's name

## Other errors.

rooms_err_no_renter = This renter no longer exists
rooms_err_no_document = This document no longer exists
rooms_err_no_phone = This phone number no longer exists
rooms_err_no_room = This room no longer exists
rooms_err_no_stay = This stay no longer exists
rooms_err_no_rent_change = This rent change no longer exists
rooms_err_no_adjustment = This adjustment no longer exists
rooms_err_no_file = This file no longer exists
rooms_err_billing_order = Billing end month cannot be before billing start month
rooms_err_room_missing = Room { $code } doesn't exist
rooms_err_not_rentable = Room { $code } is marked not for rent{ $hint ->
    [settings] . Change that in the room's settings first.
   *[none] { "" }
}
rooms_err_pick_room = Pick a room
rooms_err_already_lives = { $name } already lives in room { $code }
rooms_err_end_before_start = The end date is before the start date
rooms_err_ongoing = They already have an ongoing stay in this room
rooms_err_ended = This stay has already ended
rooms_err_move_out_before = The move-out date is before they moved in
rooms_err_old_billed = The old room is already billed for { month_year }. Bill the new room from a later month, or enter until when the old room is billed.
rooms_err_pick_target = Pick the room they move to
rooms_err_same_room = Pick a different room
rooms_err_moving_before = The moving date is before they moved in
rooms_err_effective_before = Effective month cannot be before the stay's billing start month
rooms_err_adjustment_kind = Pick override or adjustment
rooms_err_override_exists = There is already a rent override for { month_year }. Delete it first to replace it.
rooms_err_dob_future = The date of birth is in the future
rooms_err_age_whole = Age must be a whole number
rooms_err_age_range = Age must be between 0 and 130
rooms_err_phones_max = A renter can have at most { $max } phone numbers
rooms_err_document_type = Pick the document type
rooms_err_document_name = Name the document (e.g. Driving licence)
rooms_err_files_max = A document can have at most { $max } files
# `$list` is made of `rooms_blocker` / `rooms_blocker_opening`.
rooms_err_cannot_delete = Cannot delete { $name }: they have { $list }. Renters with stays, payments, adjustments, documents, photos or a non-zero opening balance cannot be deleted.
rooms_blocker = { $what ->
    [stay] { $count ->
        [one] { $count } stay
       *[other] { $count } stays
    }
    [payment] { $count ->
        [one] { $count } payment
       *[other] { $count } payments
    }
    [adjustment] { $count ->
        [one] { $count } adjustment
       *[other] { $count } adjustments
    }
    [document] { $count ->
        [one] { $count } document
       *[other] { $count } documents
    }
   *[file] { $count ->
        [one] { $count } uploaded file
       *[other] { $count } uploaded files
    }
}
rooms_blocker_opening = { $amount } opening balance

## Toasts. English shows the activity line itself (`$summary`); Hindi has a
## sentence per `$action`.

rooms_done = { $summary }
rooms_nothing_changed = Nothing changed.
rooms_already_primary = Already the primary number.

## Labels.

room_state = { $state ->
    [occupied] Occupied
    [vacant] Vacant
   *[not_rentable] Not for rent
}
rooms_before_records = Before records
rooms_now = now
document_type = { $kind ->
    [aadhaar] Aadhaar
    [pan] PAN card
    [voter_id] Voter ID
   *[other] Other
}

## Page frame, plan and table (`views/rooms.rs`, `views/rooms/plan.rs`).

rooms_mode = { $mode ->
    [plan] Plan
    [renters] { common_renters }
    [activity] Activity
   *[rooms] { header_rooms }
}
rooms_none = None
rooms_of_rentable = of rentable rooms
rooms_renters_now = Renters now
rooms_rent_agreed = { rent_per_month } agreed
room_name = Room { $code }
rooms_filter_label = Show rooms
rooms_filter = { $filter ->
    [vacant] Vacant
    [occupied] Occupied
    [not_rentable] Not for rent
   *[all] All
}
rooms_table_empty = No rooms here
rooms_table_empty_hint = No room matches this filter.
rooms_col_room = Room
rooms_col_status = Status
plan_load_failed = Couldn't load rooms
plan_hint = Tap a room to open it
plan_undrawn = Not on the plan:
plan_floor = { $floor ->
    [0] Ground floor
    [1] First floor
   *[other] Floor { $floor }
}
plan_floor_count = { $rooms } rooms · { $vacant } vacant
# `$label` is the drawing's own English text.
plan_fixture = { $label }
