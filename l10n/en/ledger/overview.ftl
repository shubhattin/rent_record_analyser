### Monthly tab, summary tiles and the strip above the tabs (`views/overview.rs`).

## Trends tiles.

tile_occupancy = Occupancy
tile_all_occupied = All occupied
tile_vacant = { $count } vacant
tile_agreed_rent = Agreed monthly rent
tile_no_stays = No active stays yet
tile_active_renters = { $count ->
    [one] { $count } active renter
   *[other] { $count } active renters
}
tile_lifetime_net = Lifetime net
tile_months_recorded = { $count ->
    [one] { $count } month recorded
   *[other] { $count } months recorded
}
tile_electricity = Electricity (last 12m)
tile_no_bills = No bills in last 12m
tile_no_rent = No rent in last 12m
tile_of_rent = { $pct } of rent

## Collection & backlog card (admins and viewers).

fig_cycle_remaining = This cycle remaining
fig_all_settled = All settled
fig_renters_pending = { $count ->
    [one] { $count } renter pending
   *[other] { $count } renters pending
}
fig_backlog = Total backlog (बकाया)
fig_no_dues = No dues
fig_across_renters = { $count ->
    [one] Across { $count } renter
   *[other] Across { $count } renters
}
fig_collected = Collected this cycle
fig_awaiting = { $amount } awaiting approval
fig_advance = Advance credit
fig_paid_ahead = Paid ahead
fig_held = Held by collectors
fig_held_from = { $amount } from { $month }
fig_across_collectors = { $count ->
    [one] Across { $count } collector
   *[other] Across { $count } collectors
}
fig_net_owner = Net with owner
fig_of_expected = Of { $amount } expected
collection_title = Collection & backlog
collection_view_renters = View renters
collection_progress = { $collected } of { $expected } collected ({ $pct }%)
collection_progress_label = Rent collected for { $month }
# A link to the rooms page sits between `before` and `after`.
collection_empty =
    .before = Register renters on
    .link = Rooms
    .after = to track monthly collection and dues.

## Strip above the tabs.

strip_avg = Avg / month

## Monthly tab.

overview_load_failed = Couldn't load records
overview_empty = No records yet
overview_paid = { $count } paid
overview_months_shown = { $shown } of { $total } months
