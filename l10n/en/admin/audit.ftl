### Audit logs page (`views/audit.rs`). The entries themselves are stored in
### English.

audit_intro = Every change across payments, rooms, renters, billing and access. Visible to admins only.
audit_entity = { $entity ->
    [record] Records
    [renter] Renters
    [phone] Phones
    [stay] Stays
    [room] Rooms
    [rate_change] Rent changes
    [adjustment] Adjustments
    [document] Documents
    [file] Files
    [permission] Permissions
    [hold] Withheld funds
   *[all] All
}
audit_shown = { $shown } of { $total } entries
audit_load_failed = Couldn't load the audit log
audit_empty = No entries
audit_empty_hint = Changes show up here with who made them.
audit_details = Details (JSON)
