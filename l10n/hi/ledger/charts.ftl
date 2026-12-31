### प्रवृत्ति टैब के आलेख (`views/charts.rs`)।

charts_chart = आलेख
charts_metric = { $metric ->
    [net] { common_net }
    [rent] { common_rent }
    [electricity] { common_electricity }
   *[all] सब
}
charts_range_label = अवधि
charts_range = { $months ->
    [6] 6 मास
    [12] 12 मास
    [24] 2 वर्ष
   *[0] सब
}
charts_range_net = अवधि का शुद्ध
charts_range_avg = अवधि माध्य / मास
charts_best_month = सर्वोत्तम मास
charts_lowest_month = न्यूनतम मास
charts_electricity_total = बिजली योग
charts_months = { $count } मास
charts_no_rent = अवधि में कोई भाड़ा नहीं
charts_detail_rent = { common_rent } { $amount }
charts_detail_electricity = { common_electricity } { $amount }
charts_detail_net = { common_net } { $amount }
charts_highest = अधिकतम: { $month } में { $amount }
charts_below_zero = { $count } मास शून्य से नीचे (स्तंभ नहीं)
charts_load_failed = प्रवृत्तियाँ प्राप्त नहीं हो सकीं
charts_empty = अभी आलेख हेतु कुछ नहीं
charts_net_month = प्रति मास शुद्ध
charts_rent_month = प्रति मास प्राप्त भाड़ा
charts_electricity_month = प्रति मास बिजली देयक
charts_net_year = प्रति वर्ष शुद्ध
charts_year = वर्ष
charts_months_head = मास
