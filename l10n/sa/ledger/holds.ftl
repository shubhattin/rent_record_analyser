### धारितं हस्तान्तरितं च भाटकम् (`features/holds.rs`, `views/holds.rs`)।

hold_kind = { $kind ->
    [settled] हस्तान्तरितम्
   *[held] धारितम्
}
hold_done = { hold_kind }: { month_year } मासस्य { $amount }
hold_err_missing = इयं प्रविष्टिरिदानीं नोपलब्धा।
hold_err_holder = कस्य पार्श्वे धनम् अस्तीति चिनोतु
hold_err_kind = धारितं हस्तान्तरितं वा चिनोतु
hold_err_date = मान्यं दिनाङ्कं लिखतु
hold_err_month = इदं धनं कस्य मासस्येति चिनोतु

## पत्रकं तस्य संवादाश्च (`views/holds.rs`)।

holds_title = धारितभाटकम्
holds_intro_all = अधिवासिभ्यः प्राप्तं यद्भाटकम् अद्यापि सङ्ग्राहकपार्श्वे वर्तते हस्तान्तरितं वा।
holds_intro_own = यद्भाटकं भवता स्वपार्श्वे रक्षितं हस्तान्तरितं वा।
holds_held = { $amount } धारितम्
holds_extra = { $amount } अधिकं हस्तान्तरितम्
holds_all_settled = सर्वं हस्तान्तरितम् (₹0 धारितम्)
holds_current = सम्प्रति धारितम्: { $amount }
holds_current_own = सम्प्रति भवतः पार्श्वे: { $amount }
holds_empty = अद्यावधि किमपि धारितभाटकं नाङ्कितम्।
holds_me = अहम् ({ $name })
holds_kind = प्रकारः
holds_collector = सङ्ग्राहकः
holds_record = अङ्कयतु
holds_record_admin = धारणं हस्तान्तरणं वाङ्कयतु
holds_record_own = धारणम् अङ्कयतु
holds_record_title = धारितभाटकम् अङ्कयतु
holds_record_intro_admin = अधिवासिभ्यः प्राप्तं भाटकं यत् स्वपार्श्वे रक्षितं स्वामिने वा हस्तान्तरितम्।
holds_record_intro_own = अधिवासिभ्यः प्राप्तं भाटकं यद्भवता रक्षितम्। हस्तान्तरणं प्रशासकोऽङ्कयति।
holds_notes_hint = यथा व्ययार्थं रक्षितधनम् / UPI द्वारा हस्तान्तरितम्
holds_recorded = प्रविष्टिरङ्किता
holds_err_admin_handover = हस्तान्तरणं केवलं प्रशासका अङ्कयितुं शक्नुवन्ति।
holds_err_collector = सूचीतः सङ्ग्राहकं चिनोतु
holds_delete = प्रविष्टिं विलोपयतु
holds_delete_title = इमां प्रविष्टिं विलोपयतु?
holds_delete_warning = { " " }— इयं स्थायीरूपेण विलोप्स्यते, धारितराशिश्च तदनुसारं परिवर्तिष्यते।
holds_deleted = प्रविष्टिर्विलोपिता
