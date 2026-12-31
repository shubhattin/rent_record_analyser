### Payments: validation and toasts from `features/records.rs`, and the
### Records tab (`views/records_table.rs`).

## Shared by the form, the table and the approval dialogs.

record_kind = { $kind ->
    [electricity] { common_electricity }
   *[rent] { common_rent }
}
record_field = { $field ->
    [type] Type
    [amount] Amount
    [date] Paid on
    [month] For month
    [renter] Renter
   *[notes] Notes
}
# The renter select of the record form.
record_renter_current = { $name } · Room { $rooms }
record_renter_past = { $name } (past)

## What a write did (toasts). `$month` is 1–12; `$has_renter` is yes / no.

record_describe = { $amount } for { month_year }{ $has_renter ->
    [yes] { " " }from { $renter }
   *[no] { "" }
}
record_done = { $outcome ->
    [reopened] { record_describe }. It now awaits approval again.
    [deleted] Deleted { record_describe }
    [restored] Put back { record_describe }
   *[plain] { record_describe }
}

## Errors.

record_err_type = Choose rent or electricity
record_err_date = Enter a valid payment date
record_err_month = Choose the month this payment is for
record_err_amount_whole = Amount must be a whole number of rupees
record_err_amount_range = Amount must be between ₹1 and { $max }
record_err_renter = Pick a valid renter
record_err_electricity_renter = Electricity records cannot be linked to a renter
record_err_notes = Notes can be at most { $max } characters
record_err_missing = This record no longer exists
record_err_not_own = You can only edit payments you added
record_err_not_pending = This payment is not awaiting approval
record_err_changed = This payment changed since you opened it; review it again
record_err_renter_missing = Selected renter no longer exists
record_err_renter_required = Pick the renter for this payment
record_err_admin_add_electricity = Only admins can add electricity records
record_err_admin_edit_electricity = Only admins can edit electricity records
record_err_admin_edit_unlinked = Only admins can edit unlinked records
record_err_untracked = This request is from before edits were tracked, so it may be an edit of an approved payment. Use Edit or Delete instead
record_err_corrupt = The approved values of this payment are missing; edit the payment, then approve it
record_err_previous_renter = The renter this payment was linked to before no longer exists; edit the payment, then approve it

## Records tab (`views/records_table.rs`).

records_filter_label = { $group ->
    [type] Filter by type
   *[approval] Filter by approval
}
records_filter = { $filter ->
    [rent] { common_rent }
    [electricity] { common_electricity }
   *[all] All
}
records_status = { $status ->
    [approved] Approved
    [pending] { common_pending }
   *[all] All
}
records_shown = { $shown } of { $total } records
records_empty = No records
records_empty_filter = Nothing matches this filter yet.
records_added_by_head = Added by
records_actions = Actions
# One row, in the approve / reject / delete dialogs.
records_row_summary = { $amount } { $kind ->
    [electricity] electricity
   *[rent] rent
}{ $has_renter ->
    [yes] { " " }from { $renter }
   *[no] { "" }
} for { month_year }, paid on { $date }
records_no_difference = No difference from the approved values (it was changed back)
records_nothing_restored = Nothing changes; it only counts as approved again
records_for_month = for { $month }
records_edited = Edited
    .title = Changed after approval; awaiting approval again
records_open_renter = Open renter profile
records_unlinked = Not linked to a renter
records_amount_before = Approved amount before the edit
records_row_actions = Record actions
records_load_more = Load { $count } more
records_edit_title = Edit record
records_save_title = Save these changes?
records_added_by = Added by
records_updated = Record updated
records_edit_warning =
    .before = This payment is approved. Saving a change moves it back to
    .bold = awaiting approval
    .after = until an admin approves it again.
records_approve_title = Approve this payment?
records_approve_edit_title = Approve this edit?
# Around the name of who added or edited the payment, after its summary.
records_by =
    .added = , added by{ " " }
    .edited = , edited by{ " " }
    .added_end = .
    .edited_end = .
records_approved = Record approved
records_approve_failed = Could not approve
records_changed_since = Changed since it was approved (before → now)
records_reject_link = Reject…
records_reject_title = Reject and delete this payment?
records_reject_edit_title = Reject this edit?
records_rejected = Rejected
records_reject_failed = Could not reject
records_reject_warning =
    .before = The payment is
    .bold = deleted permanently
    .after = . Only do this if the money was never received. To fix a wrong amount, month or renter, edit the payment instead.
records_reject_edit_warning = The change is thrown away and the payment goes back to the values that were approved, and counts as approved again. Any change made since, by anyone, is undone too. To keep part of it, edit the payment instead.
records_put_back = What is put back (now → after rejecting)
records_ack_delete = I understand this payment will be deleted and cannot be restored.
records_ack_undo = I understand this edit will be undone.
records_tick_to_confirm = Tick the box to confirm
records_delete_title = Delete this payment?
records_deleted = Record deleted
