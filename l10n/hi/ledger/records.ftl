### भुगतान: `features/records.rs` की जाँच और सूचनाएँ, तथा प्रविष्टियाँ टैब
### (`views/records_table.rs`)।

## प्रपत्र, सारणी और अनुमोदन-संवादों में साझा।

record_kind = { $kind ->
    [electricity] { common_electricity }
   *[rent] { common_rent }
}
record_field = { $field ->
    [type] प्रकार
    [amount] राशि
    [date] भुगतान-तिथि
    [month] किस मास का
    [renter] अधिवासी
   *[notes] टिप्पणी
}
record_renter_current = { $name } · कक्ष { $rooms }
record_renter_past = { $name } (पूर्व)

## लेखन का परिणाम (सूचनाएँ)।

record_describe = { month_year } का { $amount }{ $has_renter ->
    [yes] , { $renter } से
   *[no] { "" }
}
record_done = { $outcome ->
    [reopened] { record_describe }। अब यह पुनः अनुमोदन हेतु लंबित है।
    [deleted] विलोपित: { record_describe }
    [restored] पुनःस्थापित: { record_describe }
   *[plain] { record_describe }
}

## त्रुटियाँ।

record_err_type = भाड़ा अथवा बिजली चुनें
record_err_date = मान्य भुगतान-तिथि भरें
record_err_month = यह भुगतान किस मास का है, चुनें
record_err_amount_whole = राशि पूर्ण रुपयों में हो
record_err_amount_range = राशि ₹1 से { $max } के बीच हो
record_err_renter = मान्य अधिवासी चुनें
record_err_electricity_renter = बिजली की प्रविष्टि किसी अधिवासी से नहीं जुड़ सकती
record_err_notes = टिप्पणी अधिकतम { $max } अक्षरों की हो
record_err_missing = यह प्रविष्टि अब उपलब्ध नहीं
record_err_not_own = आप केवल अपने जोड़े हुए भुगतान संपादित कर सकते हैं
record_err_not_pending = यह भुगतान अनुमोदन हेतु लंबित नहीं है
record_err_changed = खोलने के पश्चात यह भुगतान परिवर्तित हो गया है; पुनः देखें
record_err_renter_missing = चयनित अधिवासी अब उपलब्ध नहीं
record_err_renter_required = इस भुगतान का अधिवासी चुनें
record_err_admin_add_electricity = बिजली की प्रविष्टि केवल प्रशासक जोड़ सकते हैं
record_err_admin_edit_electricity = बिजली की प्रविष्टि केवल प्रशासक संपादित कर सकते हैं
record_err_admin_edit_unlinked = असंबद्ध प्रविष्टियाँ केवल प्रशासक संपादित कर सकते हैं
record_err_untracked = यह अनुरोध परिवर्तनों के अभिलेखन से पहले का है, अतः यह किसी अनुमोदित भुगतान का संपादन हो सकता है। इसके स्थान पर संपादन अथवा विलोपन करें
record_err_corrupt = इस भुगतान के अनुमोदित मान अनुपलब्ध हैं; भुगतान संपादित करके फिर अनुमोदित करें
record_err_previous_renter = जिस अधिवासी से यह भुगतान पहले जुड़ा था, वह अब उपलब्ध नहीं; भुगतान संपादित करके फिर अनुमोदित करें

## प्रविष्टियाँ टैब (`views/records_table.rs`)।

records_filter_label = { $group ->
    [type] प्रकार से छाँटें
   *[approval] अनुमोदन से छाँटें
}
records_filter = { $filter ->
    [rent] { common_rent }
    [electricity] { common_electricity }
   *[all] सब
}
records_status = { $status ->
    [approved] अनुमोदित
    [pending] { common_pending }
   *[all] सब
}
records_shown = { $total } में से { $shown } प्रविष्टियाँ
records_empty = कोई प्रविष्टि नहीं
records_empty_filter = इस छँटाई से अभी कुछ मेल नहीं खाता।
records_added_by_head = प्रविष्टकर्ता
records_actions = क्रियाएँ
records_row_summary = { month_year } का { $amount } { $kind ->
    [electricity] बिजली
   *[rent] भाड़ा
}{ $has_renter ->
    [yes] , { $renter } से
   *[no] { "" }
}, भुगतान-तिथि { $date }
records_no_difference = अनुमोदित मानों से कोई अंतर नहीं (पूर्ववत कर दिया गया)
records_nothing_restored = कुछ परिवर्तित नहीं होगा; यह केवल पुनः अनुमोदित गिना जाएगा
records_for_month = { $month } का
records_edited = संपादित
    .title = अनुमोदन के पश्चात परिवर्तित; पुनः अनुमोदन लंबित
records_open_renter = अधिवासी का विवरण खोलें
records_unlinked = किसी अधिवासी से असंबद्ध
records_amount_before = संपादन से पहले की अनुमोदित राशि
records_row_actions = प्रविष्टि की क्रियाएँ
records_load_more = { $count } और लाएँ
records_edit_title = प्रविष्टि संपादन
records_save_title = ये परिवर्तन सहेजें?
records_added_by = प्रविष्टकर्ता:
records_updated = प्रविष्टि अद्यतित
records_edit_warning =
    .before = यह भुगतान अनुमोदित है। परिवर्तन सहेजने पर यह फिर से
    .bold = अनुमोदन-लंबित
    .after = हो जाएगा, जब तक कोई प्रशासक पुनः अनुमोदन न करे।
records_approve_title = इस भुगतान का अनुमोदन करें?
records_approve_edit_title = इस संपादन का अनुमोदन करें?
records_by =
    .added = { " — " }
    .edited = { " — " }
    .added_end = { " " }द्वारा जोड़ा गया।
    .edited_end = { " " }द्वारा संपादित।
records_approved = प्रविष्टि अनुमोदित
records_approve_failed = अनुमोदन नहीं हो सका
records_changed_since = अनुमोदन के पश्चात परिवर्तन (पहले → अब)
records_reject_link = अस्वीकार…
records_reject_title = इस भुगतान को अस्वीकार कर हटाएँ?
records_reject_edit_title = इस संपादन को अस्वीकार करें?
records_rejected = अस्वीकृत
records_reject_failed = अस्वीकार नहीं हो सका
records_reject_warning =
    .before = यह भुगतान
    .bold = स्थायी रूप से हटा दिया जाएगा
    .after = । ऐसा तभी करें जब राशि कभी प्राप्त न हुई हो। अशुद्ध राशि, मास अथवा अधिवासी सुधारने के लिए भुगतान का संपादन करें।
records_reject_edit_warning = परिवर्तन त्याग दिया जाएगा, भुगतान अनुमोदित मानों पर लौट आएगा और पुनः अनुमोदित गिना जाएगा। तब से किसी के भी द्वारा किया गया परिवर्तन भी पूर्ववत हो जाएगा। इसका कुछ भाग रखना हो तो भुगतान का संपादन करें।
records_put_back = क्या पुनःस्थापित होगा (अब → अस्वीकार के पश्चात)
records_ack_delete = मुझे ज्ञात है कि यह भुगतान हटा दिया जाएगा और पुनःस्थापित नहीं हो सकेगा।
records_ack_undo = मुझे ज्ञात है कि यह संपादन पूर्ववत हो जाएगा।
records_tick_to_confirm = पुष्टि के लिए चिह्न लगाएँ
records_delete_title = यह भुगतान हटाएँ?
records_deleted = प्रविष्टि विलोपित
