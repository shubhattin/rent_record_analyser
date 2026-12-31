### पूरे ऐप में साझा शब्द। दूसरी फ़ाइलें इन्हें `{ message_id }` से दोहराती हैं।

## अधिकार-भूमिकाएँ (`features::auth::Access`)।

access_role = { $role ->
    [admin] प्रशासक
    [adder] अभिलेखक
    [none] अधिकार नहीं
   *[viewer] दर्शक
}

## अनेक स्थानों पर प्रयुक्त बटन और क्रियाएँ।

common_cancel = निरस्त
common_dismiss = हटाएँ
common_done = संपन्न
common_back = पीछे

## मास और तिथियाँ (`features::lang`)।

month_name = { $month ->
    [1] जनवरी
    [2] फ़रवरी
    [3] मार्च
    [4] अप्रैल
    [5] मई
    [6] जून
    [7] जुलाई
    [8] अगस्त
    [9] सितंबर
    [10] अक्टूबर
    [11] नवंबर
   *[12] दिसंबर
}
month_abbr = { $month ->
    [1] जन॰
    [2] फ़र॰
    [3] मार्च
    [4] अप्रैल
    [5] मई
    [6] जून
    [7] जुल॰
    [8] अग॰
    [9] सित॰
    [10] अक्टू॰
    [11] नव॰
   *[12] दिस॰
}
month_year = { month_name } { $year }
month_abbr_year = { month_abbr } { $year }
date_short = { $day } { month_abbr } { $year }
# हिंदी में क्रमसूचक प्रत्यय नहीं: `5 मार्च`।
day_month = { $day } { month_abbr }

## साझा नाम और स्थितियाँ।

common_db_error = आँकड़े लाने में त्रुटि, पुनः प्रयास करें।
common_pending = लंबित
common_awaiting_approval = अनुमोदन लंबित
common_total = योग
common_rent = किराया
common_electricity = बिजली
common_show_more = { $count } और दिखाएँ
common_show_all = सब दिखाएँ
common_net = शुद्ध
common_unknown = अज्ञात
common_add = जोड़ें
common_continue = आगे
common_optional = (वैकल्पिक)
common_approve = अनुमोदन
common_reject = अस्वीकार
common_edit = संपादन
common_delete = हटाएँ
common_save = सहेजें
common_confirm = पुष्टि
common_delete_failed = हटाया नहीं जा सका
common_cannot_undo = { " " }इसे पूर्ववत नहीं किया जा सकता।
common_load_more = और लाएँ
common_someone = कोई
time_short = { $half ->
    [am] पूर्वाह्न
   *[pm] अपराह्न
} { $hour }:{ $minute }
common_date = तिथि
common_close = बंद करें
common_remove = हटाएँ
common_renters = किरायेदार
