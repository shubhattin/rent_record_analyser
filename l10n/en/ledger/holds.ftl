### Withheld / handed-over rent (`features/holds.rs`, `views/holds.rs`).

hold_kind = { $kind ->
    [settled] Handed over
   *[held] Withheld
}
hold_done = { hold_kind } { $amount } for { month_year }
hold_err_missing = This entry no longer exists.
hold_err_holder = Choose who holds the money
hold_err_kind = Choose withheld or handed over
hold_err_date = Enter a valid date
hold_err_month = Choose the month this money is from

## The card and its dialogs (`views/holds.rs`).

holds_title = Withheld rent
holds_intro_all = Rent collected from renters that a collector is still holding or has handed over.
holds_intro_own = Rent you held back from collections or handed over.
holds_held = { $amount } held
holds_extra = { $amount } extra handed over
holds_all_settled = All handed over (₹0 held)
holds_current = Currently held: { $amount }
holds_current_own = Currently held by you: { $amount }
holds_empty = No withheld rent recorded yet.
holds_me = Me ({ $name })
holds_kind = Kind
holds_collector = Collector
holds_record = Record
holds_record_admin = Record withheld / handover
holds_record_own = Record withheld
holds_record_title = Record withheld rent
holds_record_intro_admin = Rent already collected from renters that was kept back, or handed over to the owner later.
holds_record_intro_own = Rent already collected from renters that you kept back. An admin records when you hand it over.
holds_notes_hint = e.g. Cash kept for expenses / Handed over via UPI
holds_recorded = Entry recorded
holds_err_admin_handover = Only admins can record handovers.
holds_err_collector = Choose a collector from the list
holds_delete = Delete entry
holds_delete_title = Delete this entry?
# Follows the entry's own text.
holds_delete_warning = { " " }is deleted for good, and the amount held changes accordingly.
holds_deleted = Entry deleted
