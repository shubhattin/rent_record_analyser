### Trends tab charts (`views/charts.rs`).

charts_chart = Chart
charts_metric = { $metric ->
    [net] { common_net }
    [rent] { common_rent }
    [electricity] { common_electricity }
   *[all] All
}
charts_range_label = Range
charts_range = { $months ->
    [6] 6 months
    [12] 12 months
    [24] 2 years
   *[0] All
}
charts_range_net = Range net
charts_range_avg = Range avg / month
charts_best_month = Best month
charts_lowest_month = Lowest month
charts_electricity_total = Electricity total
charts_months = { $count ->
    [one] { $count } month
   *[other] { $count } months
}
charts_no_rent = No rent in range
charts_detail_rent = { common_rent } { $amount }
charts_detail_electricity = { common_electricity } { $amount }
charts_detail_net = { common_net } { $amount }
charts_highest = Highest: { $amount } in { $month }
# The chart draws no bars below zero.
charts_below_zero = { $count ->
    [one] { $count } month below zero (no bar)
   *[other] { $count } months below zero (no bars)
}
charts_load_failed = Couldn't load trends
charts_empty = Nothing to chart yet
charts_net_month = Net per month
charts_rent_month = Rent received per month
charts_electricity_month = Electricity bills per month
charts_net_year = Net per year
charts_year = Year
charts_months_head = Months
