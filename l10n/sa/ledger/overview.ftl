### मासिकपटलः, सारांशपत्रकाणि, पटलोपरिपट्टिका च (`views/overview.rs`)।

## प्रवृत्तिपत्रकाणि।

tile_occupancy = अधिभोगः
tile_all_occupied = सर्वे पूर्णाः
tile_vacant = { $count ->
    [1] { $count } रिक्तः
    [2] { $count } रिक्तौ
   *[other] { $count } रिक्ताः
}
tile_agreed_rent = निर्धारितमासिकभाटकम्
tile_no_stays = अद्यावधि कोऽपि सक्रियनिवासो नास्ति
tile_active_renters = { $count ->
    [1] { $count } सक्रियाधिवासी
    [2] { $count } सक्रियाधिवासिनौ
   *[other] { $count } सक्रियाधिवासिनः
}
tile_lifetime_net = समग्रशुद्धम्
tile_months_recorded = { $count ->
    [1] { $count } मासोऽङ्कितः
    [2] { $count } मासावङ्कितौ
   *[other] { $count } मासा अङ्किताः
}
tile_electricity = विद्युत् (गत 12 मासाः)
tile_no_bills = गतेषु 12 मासेषु कोऽपि देयको नास्ति
tile_no_rent = गतेषु 12 मासेषु भाटकं नास्ति
tile_of_rent = भाटकस्य { $pct }

## सङ्ग्रहदेयशेषपत्रकम्।

fig_cycle_remaining = अस्मिन् चक्रे शेषः
fig_all_settled = सर्वं परिशोधितम्
fig_renters_pending = { $count ->
    [1] { $count } अधिवासी शेषः
    [2] { $count } अधिवासिनौ शेषौ
   *[other] { $count } अधिवासिनः शेषाः
}
fig_backlog = समग्रदेयशेषः
fig_no_dues = देयशेषो नास्ति
fig_across_renters = { $count ->
    [1] { $count } अधिवासिनि
    [2] { $count } अधिवासिनोः
   *[other] { $count } अधिवासिषु
}
fig_collected = अस्मिन् चक्रे प्राप्तम्
fig_awaiting = { $amount } अनुमोदनलम्बितम्
fig_advance = अग्रिमधनम्
fig_paid_ahead = अग्रिमं प्रदत्तम्
fig_held = सङ्ग्राहकधारितम्
fig_held_from = { $month } मासस्य { $amount }
fig_across_collectors = { $count ->
    [1] { $count } सङ्ग्राहकपार्श्वे
    [2] { $count } सङ्ग्राहकयोः पार्श्वे
   *[other] { $count } सङ्ग्राहकाणां पार्श्वे
}
fig_net_owner = स्वामिनः पार्श्वे शुद्धम्
fig_of_expected = अपेक्षिते { $amount } मध्ये
collection_title = सङ्ग्रहो देयशेषश्च
collection_view_renters = अधिवासिनो दर्शयतु
collection_progress = { $expected } मध्ये { $collected } प्राप्तम् ({ $pct }%)
collection_progress_label = { $month } मासस्य प्राप्तभाटकम्
collection_empty =
    .before = मासिकसङ्ग्रहं देयशेषं च द्रष्टुम्
    .link = कक्षाः
    .after = पृष्ठे अधिवासिनो योजयतु।

## पटलोपरिपट्टिका।

strip_avg = माध्यम् / मासः

## मासिकपटलः।

overview_load_failed = प्रविष्टयो न प्राप्ताः
overview_empty = अद्यावधि कापि प्रविष्टिर्नास्ति
overview_paid = { $count } प्रदत्तम्
overview_months_shown = { $total } मध्ये { $shown } मासाः
