### अधिवासिपटलस्तस्य संवादाश्च (`views/rooms/renter_panel.rs`)।

renter_load_failed = अधिवासी न प्राप्तः
renter_pick = अधिवासिनं चिनोतु
    .hint = तस्य विवरणम्, प्रलेखाः, कुत्र च निवसति स्म इति सर्वम् अत्र दृश्यते।
renter_none = अधिवासी न प्राप्तः
    .hint = सम्भवतो विलोपितोऽस्ति।

## विवरणम्।

renter_born = जन्म
renter_about_age = प्रायः { $age }
renter_not_here = सम्प्रति अत्र न निवसति
renter_added_by = { $date } दिनाङ्के { $name } इत्यनेन योजितः
renter_added_someone = केनचित्
renter_actions = अधिवासिक्रियाः
renter_edit = विवरणसम्पादनम्
    .text = केवलं नाम आवश्यकम्। जन्मदिनाङ्कश्चेद् आयुस्तस्माद् एव गण्यते।
renter_updated = अधिवासी अद्यतितः
renter_photo = चित्रम्
renter_photo_of = { $name } इत्यस्य चित्रम्
renter_photo_open = चित्रम् उद्घाटयतु
renter_photo_add = चित्रं योजयतु
renter_photo_change = चित्रं परिवर्तयतु
renter_photo_remove = चित्रम् अपाकरोतु
renter_their_photo = एतस्य चित्रम्
renter_no_storage = अस्मिन् वितरके सञ्चिकासङ्ग्रहो न स्थापितः, अतश्चित्राणि सञ्चिकाश्च उपारोपयितुं न शक्यन्ते।
renter_open_room = कक्षम् उद्घाटयतु
renter_no_stays = अद्यावधि कक्षो नावण्टितः। मानचित्रे रिक्तकक्षं चित्वा तत्र योजयतु।

## दूरभाषसङ्ख्याः।

renter_phones = दूरभाषसङ्ख्याः
renter_no_phones = अद्यावधि दूरभाषसङ्ख्या नास्ति।
phone_primary = मुख्यम्
phone_primary_failed = मुख्यसङ्ख्या न निर्मिता
phone_add = सङ्ख्यां योजयतु
    .title = दूरभाषसङ्ख्यां योजयतु
    .text = एतस्य परिवारसदस्यस्य वा। सूचीषु मुख्यसङ्ख्या दृश्यते।
phone_added = दूरभाषसङ्ख्या योजिता
phone_edit = सङ्ख्यासम्पादनम्
    .title = दूरभाषसङ्ख्यासम्पादनम्
    .text = सूचीषु मुख्यसङ्ख्या दृश्यते।
phone_updated = दूरभाषसङ्ख्याद्यतिता
phone_remove = सङ्ख्याम् अपाकरोतु
    .title = इमां दूरभाषसङ्ख्याम् अपाकरोतु?
    .text = । यद्येषा मुख्यसङ्ख्यास्ति तर्हि अग्रिमा सङ्ख्या मुख्या भविष्यति।
phone_removed = दूरभाषसङ्ख्यापाकृता

## देयं शेषश्च।

renter_billing = देयं शेषश्च
renter_settled = परिशोधितम्
renter_due = देयशेषः
renter_up_to = { $month } पर्यन्तम्
renter_charged = समस्तदेयम्
renter_paid = प्रदत्तम्
renter_paid_pending = प्रदत्तम्, अनुमोदनलम्बितम्
renter_due_months = येषां मासानां पूर्णप्रदानं शेषमस्ति
renter_due_more = अपराश्च { $count } पूर्वमासाः
renter_due_left = { $total } मध्ये { $left } शेषः
renter_due_unpaid = { $amount } अप्रदत्तम्

## विशेषभाटकं समायोजनं च।

renter_adjustments = विशेषभाटकं समायोजनं च
renter_no_adjustments = किमपि नास्ति। निर्धारितभाटकमेव देयम्।
adjustment_kind = { $kind ->
    [override] विशेषभाटकम्
   *[adjustment] समायोजनम्
}
adjustment_choice = { $kind ->
    [override] विशेषभाटकम्: एकस्य मासस्य भाटकं परिवर्तयति
   *[adjustment] समायोजनम् (±): अतिरिक्तराशिः परित्यागो वा
}
adjustment_hint = { $kind ->
    [override] तस्य मासस्य पूर्णं भाटकम्, एतस्य सर्वकक्षान् मिलित्वा। ₹0 इत्यस्य अर्थः पूर्णपरित्यागः।
   *[adjustment] भाटकस्योपरि: अतिरिक्तराशेः कृते 500, परित्यागस्य कृते -500।
}
adjustment_summary = { $month } मासस्य { adjustment_kind } { $amount }
adjustment_add = समायोजनं योजयतु
    .text = एकस्य मासस्य देये परिवर्तनम्। स्थायीपरिवर्तनार्थम् एतस्य कक्षे “भाटकपरिवर्तनम्” उपयुङ्क्ताम्।
adjustment_added = समायोजनं योजितम्
adjustment_month = मासः
adjustment_reason_hint = यथा अर्धमासम् अत्र नासीत्
adjustment_delete = समायोजनं विलोपयतु
    .title = इदं समायोजनं विलोपयतु?
    .text = । एतस्य देयं तदनुसारं परिवर्तिष्यते।
adjustment_deleted = समायोजनं विलोपितम्

## प्रलेखाः सञ्चिकाश्च।

renter_no_documents = अद्यावधि प्रलेखो नास्ति।
document_of = { $title } – { $name }
document_add = प्रलेखं योजयतु
    .title = प्रलेखं योजयतु
    .text = पूर्वं प्रलेखं योजयतु, ततस्तस्य चित्राणि (पुरतः पृष्ठतश्च) PDF सञ्चिकां वोपारोपयतु।
document_added = प्रलेखो योजितः
document_added_next = { $done }। इदानीं तस्य चित्राणि PDF सञ्चिकां वा योजयतु।
document_name = प्रलेखनाम
    .placeholder = यथा वाहनचालनानुज्ञप्तिः
document_number_hint = यथा तस्मिन् मुद्रितम्
document_delete = प्रलेखं विलोपयतु
    .title = इमं प्रलेखं विलोपयतु?
    .text = { " " }तस्य सर्वाः सञ्चिकाश्च स्थायीरूपेण विलोप्स्यन्ते।
document_deleted = प्रलेखो विलोपितः
file_of = { $title } इत्यस्य एका सञ्चिका
file_open = उद्घाटयतु ({ $size })
file_add = चित्रं PDF वा योजयतु
file_add_page = अपरं पृष्ठं योजयतु
file_remove = सञ्चिकाम् अपाकरोतु
    .title = इमां सञ्चिकाम् अपाकरोतु?
    .before = { "" }
    .after = { " " }स्थायीरूपेण विलोप्स्यते।
file_removed = सञ्चिकापाकृता

## अधिवासिविलोपनम्।

renter_danger = सावधानम्
    .text = अनेन अधिवासिना सह कोऽपि निवासः, प्रदानम्, समायोजनं प्रलेखो वा न सम्बद्धः। विलोपनेन विवरणं स्थायीरूपेण नङ्क्ष्यति।
renter_delete = अधिवासिनं विलोपयतु
    .title = { $name } विलोपयतु?
    .text = अनेन पूर्णविवरणं (नाम, दूरभाषः, आयुः, टिप्पणी, आरम्भिकशेषश्च) स्थायीरूपेण नङ्क्ष्यति, पुनःप्राप्तुं च न शक्यते। केवलं प्रमादाद् योजितान् अधिवासिनो विलोपयतु।
renter_delete_blocked = { $name } विलोपयितुं न शक्यते: एतस्य { $list } सन्ति। येभ्यः कदापि कक्ष आवण्टितो येषां वा प्रदानानि, समायोजनानि, प्रलेखाः, चित्राणि, अशून्यारम्भिकशेषो वा सन्ति, ते न विलोप्यन्ते, येन दत्तांशा न नश्येयुः।
renter_deleted = अधिवासी विलोपितः
