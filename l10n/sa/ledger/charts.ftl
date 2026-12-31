### प्रवृत्तिपटलस्य आलेखाः (`views/charts.rs`)।

charts_chart = आलेखः
charts_metric = { $metric ->
    [net] { common_net }
    [rent] { common_rent }
    [electricity] { common_electricity }
   *[all] सर्वम्
}
charts_range_label = अवधिः
charts_range = { $months ->
    [6] 6 मासाः
    [12] 12 मासाः
    [24] 2 वर्षे
   *[0] सर्वम्
}
charts_range_net = अवधिशुद्धम्
charts_range_avg = अवधिमाध्यम् / मासः
charts_best_month = सर्वोत्तममासः
charts_lowest_month = न्यूनतममासः
charts_electricity_total = विद्युद्योगः
charts_months = { $count ->
    [1] { $count } मासः
    [2] { $count } मासौ
   *[other] { $count } मासाः
}
charts_no_rent = अवधौ भाटकं नास्ति
charts_detail_rent = { common_rent } { $amount }
charts_detail_electricity = { common_electricity } { $amount }
charts_detail_net = { common_net } { $amount }
charts_highest = अधिकतमम्: { $month } मासे { $amount }
charts_below_zero = { $count ->
    [1] { $count } मासः शून्याद् अधः (स्तम्भो नास्ति)
    [2] { $count } मासौ शून्याद् अधः (स्तम्भौ न स्तः)
   *[other] { $count } मासाः शून्याद् अधः (स्तम्भा न सन्ति)
}
charts_load_failed = प्रवृत्तयो न प्राप्ताः
charts_empty = आलेखार्थं किमपि नास्ति
charts_net_month = प्रतिमासं शुद्धम्
charts_rent_month = प्रतिमासं प्राप्तभाटकम्
charts_electricity_month = प्रतिमासं विद्युद्देयकम्
charts_net_year = प्रतिवर्षं शुद्धम्
charts_year = वर्षम्
charts_months_head = मासाः
