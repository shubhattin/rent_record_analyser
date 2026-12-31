### Words and labels shared across the app. Other files reuse these with
### `{ message_id }` instead of repeating the text.

## Access roles (`features::auth::Access`).

access_role = { $role ->
    [admin] Admin
    [adder] Adder
    [none] No access
   *[viewer] Viewer
}

## Buttons and actions used in many places.

common_cancel = Cancel
common_dismiss = Dismiss
common_done = Done
common_back = Back

## Months and dates (`features::lang`). `$month` is 1–12; `$year` is text, so
## it is never grouped like a number.

month_name = { $month ->
    [1] January
    [2] February
    [3] March
    [4] April
    [5] May
    [6] June
    [7] July
    [8] August
    [9] September
    [10] October
    [11] November
   *[12] December
}
month_abbr = { $month ->
    [1] Jan
    [2] Feb
    [3] Mar
    [4] Apr
    [5] May
    [6] Jun
    [7] Jul
    [8] Aug
    [9] Sep
    [10] Oct
    [11] Nov
   *[12] Dec
}
# `March 2026`
month_year = { month_name } { $year }
# `Mar 2026`
month_abbr_year = { month_abbr } { $year }
# `5 Mar 2026`
date_short = { $day } { month_abbr } { $year }
# `5th Mar`; `$ordinal` is the day with its English suffix.
day_month = { $ordinal } { month_abbr }

## Shared labels and states.

common_db_error = Database error, try again.
common_pending = Pending
common_awaiting_approval = Awaiting approval
common_total = Total
common_rent = Rent
common_electricity = Electricity
common_show_more = Show { $count } more
common_show_all = Show all
common_net = Net
common_unknown = Unknown
common_add = Add
common_continue = Continue
common_optional = (optional)
common_approve = Approve
common_reject = Reject
common_edit = Edit
common_delete = Delete
common_save = Save
common_confirm = Confirm
common_delete_failed = Could not delete
# Starts with a space: it follows a sentence.
common_cannot_undo = { " " }This cannot be undone.
common_load_more = Load more
common_someone = Someone
# `4:58 PM`; `$minute` is two digits.
time_short = { $hour }:{ $minute } { $half ->
    [am] AM
   *[pm] PM
}
common_date = Date
common_close = Close
common_remove = Remove
common_renters = Renters
