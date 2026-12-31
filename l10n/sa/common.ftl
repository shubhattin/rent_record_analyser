### सम्पूर्णे अनुप्रयोगे साझाशब्दाः। अन्याः सञ्चिकाः `{ message_id }` इत्यनेन एतान् पुनः प्रयुञ्जते।

## अधिकारभूमिकाः (`features::auth::Access`)।

access_role = { $role ->
    [admin] प्रशासकः
    [adder] अभिलेखकः
    [none] अधिकारो नास्ति
   *[viewer] दर्शकः
}

## अनेकस्थानेषु प्रयुक्ताः गण्डाः क्रियाश्च।

common_cancel = निरसनम्
common_dismiss = अपाकरोतु
common_done = सम्पन्नम्
common_back = पूर्वम्

## मासा दिनाङ्काश्च (`features::lang`)।

month_name = { $month ->
    [1] जनवरी
    [2] फरवरी
    [3] मार्च
    [4] अप्रैल
    [5] मई
    [6] जून
    [7] जुलाई
    [8] अगस्त
    [9] सितम्बर
    [10] अक्तूबर
    [11] नवम्बर
   *[12] दिसम्बर
}
month_abbr = { $month ->
    [1] जन॰
    [2] फर॰
    [3] मार्च
    [4] अप्रै॰
    [5] मई
    [6] जून
    [7] जुल॰
    [8] अग॰
    [9] सित॰
    [10] अक्तू॰
    [11] नव॰
   *[12] दिस॰
}
month_year = { month_name } { $year }
month_abbr_year = { month_abbr } { $year }
date_short = { $day } { month_abbr } { $year }
# संस्कृते संक्षिप्ततिथिः: `5 मार्च`।
day_month = { $day } { month_abbr }

## साझानामानि स्थितयश्च।

common_db_error = दत्तनिधिदोषः, पुनः प्रयतताम्।
common_pending = लम्बितम्
common_awaiting_approval = अनुमोदनलम्बितम्
common_total = योगः
common_rent = भाटकम्
common_electricity = विद्युत्
common_show_more = अपरं { $count } दर्शयतु
common_show_all = सर्वं दर्शयतु
common_net = शुद्धम्
common_unknown = अज्ञातम्
common_add = योजयतु
common_continue = अग्रे
common_optional = (ऐच्छिकम्)
common_approve = अनुमोदनम्
common_reject = अस्वीकृतिः
common_edit = सम्पादनम्
common_delete = विलोपनम्
common_save = रक्षतु
common_confirm = पुष्टिः
common_delete_failed = विलोपनं न जातम्
common_cannot_undo = { " " }इदं पूर्ववत् कर्तुं न शक्यते।
common_load_more = अधिकम् आनयतु
common_someone = कश्चित्
time_short = { $half ->
    [am] पूर्वाह्णे
   *[pm] अपराह्णे
} { $hour }:{ $minute }
common_date = दिनाङ्कः
common_close = पिदधातु
common_remove = अपाकरोतु
common_renters = अधिवासिनः
