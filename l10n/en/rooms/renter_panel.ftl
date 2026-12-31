### Renter panel and its dialogs (`views/rooms/renter_panel.rs`).

renter_load_failed = Couldn't load the renter
renter_pick = Pick a renter
    .hint = Their details, documents and where they have lived show here.
renter_none = Renter not found
    .hint = They may have been deleted.

## Profile.

renter_born = Born
renter_about_age = about { $age }
renter_not_here = Not living here now
renter_added_by = Added by { $name } on { $date }
# `$name` in `renter_added_by` when the user is unknown.
renter_added_someone = someone
renter_actions = Renter actions
renter_edit = Edit details
    .text = Only the name is needed. With a date of birth the age is worked out from it.
renter_updated = Renter updated
renter_photo = Photo
renter_photo_of = Photo of { $name }
renter_photo_open = Open photo
renter_photo_add = Add photo
renter_photo_change = Change photo
renter_photo_remove = Remove photo
# Named in the "Remove this file?" dialog.
renter_their_photo = their photo
renter_no_storage = File storage isn't set up on this server, so photos and files can't be uploaded.
renter_open_room = Open room
renter_no_stays = Not assigned to a room yet. Pick a vacant room on the Plan and add them there.

## Phone numbers.

renter_phones = Phone numbers
renter_no_phones = No phone numbers yet.
phone_primary = Primary
phone_primary_failed = Could not set as primary
phone_add = Add phone
    .title = Add a phone number
    .text = Theirs or a family member's. The primary number is the one shown in lists.
phone_added = Phone added
phone_edit = Edit phone
    .title = Edit phone number
    .text = The primary number is the one shown in lists.
phone_updated = Phone updated
phone_remove = Remove phone
    .title = Remove this phone number?
    .text = . If it is the primary number, the next one takes its place.
phone_removed = Phone removed

## Billing and dues.

renter_billing = Billing & dues
renter_settled = Settled
renter_due = Due (बकाया)
renter_up_to = Up to { $month }
renter_charged = Charged
renter_paid = Paid
renter_paid_pending = Paid, awaiting approval
renter_due_months = Months not fully paid
renter_due_more = and { $count } earlier
renter_due_left = { $left } left of { $total }
renter_due_unpaid = { $amount } unpaid

## Overrides and adjustments.

renter_adjustments = Overrides & adjustments
renter_no_adjustments = None. Rent is charged as agreed.
adjustment_kind = { $kind ->
    [override] Rent override
   *[adjustment] Adjustment
}
adjustment_choice = { $kind ->
    [override] Rent override: replaces one month's rent
   *[adjustment] Signed adjustment: extra charge or waiver
}
adjustment_hint = { $kind ->
    [override] The whole rent for that month, for all their rooms together. ₹0 waives it.
   *[adjustment] On top of the rent: 500 for an extra charge, -500 for a waiver or write-off.
}
adjustment_summary = { adjustment_kind } { $amount } for { $month }
adjustment_add = Add adjustment
    .text = A one-off change to what they owe for a month. For a lasting change, use Change rent on their room.
adjustment_added = Adjustment added
adjustment_month = Month
adjustment_reason_hint = e.g. Away for half the month
adjustment_delete = Delete adjustment
    .title = Delete this adjustment?
    .text = . What they owe changes accordingly.
adjustment_deleted = Adjustment deleted

## Documents and files.

renter_no_documents = No documents yet.
document_of = { $title } of { $name }
document_add = Add document
    .title = Add a document
    .text = Add it first, then upload its photos (front and back) or a PDF.
document_added = Document added
document_added_next = { $done }. Now add its photos or PDF.
document_name = Name of the document
    .placeholder = e.g. Driving licence
document_number_hint = As printed on it
document_delete = Delete document
    .title = Delete this document?
    .text = { " " }and all its files are deleted for good.
document_deleted = Document deleted
file_of = a file of { $title }
file_open = Open ({ $size })
file_add = Add photo or PDF
file_add_page = Add another page
file_remove = Remove file
    .title = Remove this file?
    .before = Remove{ " " }
    .after = . It is deleted for good.
file_removed = File removed

## Delete the renter.

renter_danger = Danger zone
    .text = No stays, payments, adjustments or documents are linked to this renter. Deleting permanently removes their profile.
renter_delete = Delete renter
    .title = Delete { $name }?
    .text = This permanently deletes their profile (name, phone, age, notes and opening balance) and can't be undone. Only delete renters added by mistake.
renter_delete_blocked = Cannot delete { $name }: they have { $list }. Renters who have been allotted a room or have payments, adjustments, documents, photos or a non-zero opening balance cannot be deleted to prevent data loss.
renter_deleted = Renter deleted
