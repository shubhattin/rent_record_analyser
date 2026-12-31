### प्रदानानि: `features/records.rs` परीक्षणानि सूचनाश्च, प्रविष्टयः पटलश्च
### (`views/records_table.rs`)।

## प्रपत्रे, सारण्याम् अनुमोदनसंवादेषु च साझाशब्दाः।

record_kind = { $kind ->
    [electricity] { common_electricity }
   *[rent] { common_rent }
}
record_field = { $field ->
    [type] प्रकारः
    [amount] राशिः
    [date] प्रदानदिनाङ्कः
    [month] कस्य मासस्य
    [renter] अधिवासी
   *[notes] टिप्पणी
}
record_renter_current = { $name } · कक्षः { $rooms }
record_renter_past = { $name } (पूर्वम्)

## लेखनपरिणामाः (सूचनाः)।

record_describe = { month_year } मासस्य { $amount }{ $has_renter ->
    [yes] , { $renter } इत्यस्मात्
   *[no] { "" }
}
record_done = { $outcome ->
    [reopened] { record_describe }। इदम् इदानीं पुनरनुमोदनलम्बितम् अस्ति।
    [deleted] विलोपितम्: { record_describe }
    [restored] पुनःस्थापितम्: { record_describe }
   *[plain] { record_describe }
}

## दोषाः।

record_err_type = भाटकं विद्युतं वा चिनोतु
record_err_date = मान्यं प्रदानदिनाङ्कं लिखतु
record_err_month = इदं प्रदानं कस्य मासस्येति चिनोतु
record_err_amount_whole = राशिः पूर्णरूप्यकेषु स्यात्
record_err_amount_range = राशिः ₹1 तः { $max } मध्ये स्यात्
record_err_renter = मान्यम् अधिवासिनं चिनोतु
record_err_electricity_renter = विद्युत्प्रविष्टिः केनाप्यधिवासिना सह सम्बद्धा न भवति
record_err_notes = टिप्पणी अधिकतमं { $max } अक्षराणां स्यात्
record_err_missing = इयं प्रविष्टिरिदानीं नोपलब्धा
record_err_not_own = भवान् केवलं स्वयोजितानि प्रदानानि सम्पादयितुं शक्नोति
record_err_not_pending = इदं प्रदानम् अनुमोदनार्थं लम्बितं नास्ति
record_err_changed = उद्घाटनानन्तरम् इदं प्रदानं परिवर्तितमस्ति; पुनः पश्यतु
record_err_renter_missing = चयनितोऽधिवासी इदानीं नोपलब्धः
record_err_renter_required = अस्य प्रदानस्य अधिवासिनं चिनोतु
record_err_admin_add_electricity = विद्युत्प्रविष्टिं केवलं प्रशासका योजयितुं शक्नुवन्ति
record_err_admin_edit_electricity = विद्युत्प्रविष्टिं केवलं प्रशासकाः सम्पादयितुं शक्नुवन्ति
record_err_admin_edit_unlinked = असम्बद्धाः प्रविष्टीः केवलं प्रशासकाः सम्पादयितुं शक्नुवन्ति
record_err_untracked = अयम् अनुरोधः परिवर्तनाभिलेखनात् पूर्वतनः, अतोऽनुमोदितप्रदानस्य सम्पादनं स्यात्। अस्य स्थाने सम्पादनं विलोपनं वा करोतु
record_err_corrupt = अस्य प्रदानस्य अनुमोदितमूल्यानि नोपलब्धानि; प्रदानं सम्पाद्य पुनरनुमोदयतु
record_err_previous_renter = येनाधिवासिना सह इदं प्रदानं पूर्वं सम्बद्धमासीत्, स इदानीं नोपलब्धः; प्रदानं सम्पाद्य पुनरनुमोदयतु

## प्रविष्टयः पटलः (`views/records_table.rs`)।

records_filter_label = { $group ->
    [type] प्रकारेण शोधयतु
   *[approval] अनुमोदनेन शोधयतु
}
records_filter = { $filter ->
    [rent] { common_rent }
    [electricity] { common_electricity }
   *[all] सर्वम्
}
records_status = { $status ->
    [approved] अनुमोदितम्
    [pending] { common_pending }
   *[all] सर्वम्
}
records_shown = { $total } मध्ये { $shown } प्रविष्टयः
records_empty = कापि प्रविष्टिर्नास्ति
records_empty_filter = अनेन शोधनेन अद्यावधि किमपि न मेलति।
records_added_by_head = प्रविष्टकर्ता
records_actions = क्रियाः
records_row_summary = { month_year } मासस्य { $amount } { $kind ->
    [electricity] विद्युत्
   *[rent] भाटकम्
}{ $has_renter ->
    [yes] , { $renter } इत्यस्मात्
   *[no] { "" }
}, प्रदानदिनाङ्कः { $date }
records_no_difference = अनुमोदितमूल्येभ्यः कोऽपि भेदो नास्ति (पूर्ववत् कृतम्)
records_nothing_restored = किमपि न परिवर्तिष्यते; इदं केवलं पुनरनुमोदितं गण्यते
records_for_month = { $month } मासस्य
records_edited = सम्पादितम्
    .title = अनुमोदनानन्तरं परिवर्तितम्; पुनरनुमोदनलम्बितम्
records_open_renter = अधिवासिविवरणम् उद्घाटयतु
records_unlinked = केनाप्यधिवासिना असम्बद्धम्
records_amount_before = सम्पादनात् पूर्वम् अनुमोदितराशिः
records_row_actions = प्रविष्टिक्रियाः
records_load_more = अपरं { $count } आनयतु
records_edit_title = प्रविष्टिसम्पादनम्
records_save_title = एतानि परिवर्तनानि रक्षतु?
records_added_by = प्रविष्टकर्ता:
records_updated = प्रविष्टिरद्यतिता
records_edit_warning =
    .before = इदं प्रदानम् अनुमोदितमस्ति। परिवर्तनरक्षणेन इदं पुनः
    .bold = अनुमोदनलम्बितं
    .after = भविष्यति, यावत् कोऽपि प्रशासकः पुनरनुमोदनं न करोति।
records_approve_title = इदं प्रदानम् अनुमोदयतु?
records_approve_edit_title = इदं सम्पादनम् अनुमोदयतु?
records_by =
    .added = { " — " }
    .edited = { " — " }
    .added_end = { " " }इत्यनेन योजितम्।
    .edited_end = { " " }इत्यनेन सम्पादितम्।
records_approved = प्रविष्टिरनुमोदिता
records_approve_failed = अनुमोदनं न जातम्
records_changed_since = अनुमोदनानन्तरं परिवर्तनम् (पूर्वम् → सम्प्रति)
records_reject_link = अस्वीकृतिः…
records_reject_title = इदं प्रदानम् अस्वीकृत्य विलोपयतु?
records_reject_edit_title = इदं सम्पादनम् अस्वीकरोतु?
records_rejected = अस्वीकृतम्
records_reject_failed = अस्वीकृतिर्न जाता
records_reject_warning =
    .before = इदं प्रदानं
    .bold = स्थायीरूपेण विलोप्स्यते
    .after = । तदैव करोतु यदि राशिः कदापि न प्राप्तः। अशुद्धं राशिम्, मासमधिवासिनं वा शोधयितुं प्रदानं सम्पादयतु।
records_reject_edit_warning = परिवर्तनं त्यक्ष्यते, प्रदानम् अनुमोदितमूल्येषु प्रत्यागमिष्यति, पुनरनुमोदितं च गणिष्यते। तदारभ्य केनापि कृतं परिवर्तनमपि पूर्ववद् भविष्यति। अस्य किञ्चिद्भागं रक्षितुं प्रदानं सम्पादयतु।
records_put_back = किं पुनःस्थाप्यते (सम्प्रति → अस्वीकृत्यनन्तरम्)
records_ack_delete = जानामि यद् इदं प्रदानं विलोप्स्यते, पुनःस्थापयितुं च न शक्यते।
records_ack_undo = जानामि यद् इदं सम्पादनं पूर्ववद् भविष्यति।
records_tick_to_confirm = पुष्ट्यर्थं चिह्नं करोतु
records_delete_title = इदं प्रदानं विलोपयतु?
records_deleted = प्रविष्टिर्विलोपिता
