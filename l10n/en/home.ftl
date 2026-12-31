### Ledger page frame (`views/home.rs`): tabs and the links beside them.

home_tab = { $tab ->
    [monthly] Monthly
    [records] Records
   *[trends] Trends
}
home_links = Rooms and renters
home_link = { $link ->
    [plan] Rooms
   *[renters] { common_renters }
}
