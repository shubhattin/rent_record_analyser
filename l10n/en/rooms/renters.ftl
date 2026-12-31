### Renters list and "New renter" (`views/rooms/renters.rs`).

renters_search = Search renters
    .placeholder = Name, phone, address or room
renters_show = Show
renters_filter = { $filter ->
    [current] Living here
    [past] Moved out
   *[all] All
}
renters_left_on = Moved out { $date }
renters_no_room = No room yet
renters_new = New renter
    .text = Only the name is needed. Photo, documents and a room can be added after.
renters_add = Add renter
renters_added = Renter added
renters_load_failed = Couldn't load renters
renters_empty = No renters yet
renters_empty_hint = Add someone to a room from the Plan, or add a renter here.
renters_no_match = No one matches
renters_no_match_hint = Try another name, or show everyone.
