### कक्षाः, अधिवासिनः, निवासाः प्रलेखाश्च: `features/rooms.rs` परीक्षणानि सूचनाश्च।

## दोषेषु क्षेत्रनामानि।

rooms_field = { $what ->
    [usage] उपयोगः
    [notes] टिप्पणी
    [default_rent] मानकभाटकम्
    [monthly_rent] मासिकभाटकम्
    [deposit] प्रतिभूतिराशिः
    [start_date] आरम्भदिनाङ्कः
    [billing_start] देयारम्भमासः
    [end_date] अन्तिमदिनाङ्कः
    [billing_end] देयान्तमासः
    [move_out] प्रस्थानदिनाङ्कः
    [last_billed] अन्तिमदेयमासः
    [moving_date] स्थानान्तरणदिनाङ्कः
    [old_room_end] पूर्वकक्षस्यान्तिमदेयमासः
    [new_room_start] नूतनकक्षस्य प्रथमदेयमासः
    [effective_month] प्रभावी मासः
    [new_rent] नूतनमासिकभाटकम्
    [reason] कारणम्
    [month] मासः
    [override_rent] विशेषभाटकम्
    [adjustment_amount] समायोजनराशिः
    [dob] जन्मदिनाङ्कः
    [address] सङ्केतः
    [opening_balance] आरम्भिकशेषः
    [phone_label] दूरभाषविवरणम्
    [name] नाम
    [number] सङ्ख्या
    [rent] भाटकम्
   *[date] दिनाङ्कः
}
rooms_err_too_long = { rooms_field }: अधिकतमं { $max } अक्षराणि
rooms_err_invalid = मान्यम् { rooms_field } लिखतु
rooms_err_required = { rooms_field } लिखतु
rooms_err_money_whole = { rooms_field }: पूर्णरूप्यकाणि लिखतु
rooms_err_money_range = { rooms_field }: { $min } तः { $max } मध्ये लिखतु
rooms_err_money_zero = { rooms_field }: ₹0 न मान्यम्
rooms_err_occupants_whole = निवासिसङ्ख्या पूर्णाङ्कः स्यात्
rooms_err_occupants_range = निवासिसङ्ख्या 1 तः { $max } मध्ये स्यात्
rooms_err_phone = मान्यां दूरभाषसङ्ख्यां लिखतु
rooms_err_phone_required = दूरभाषसङ्ख्यां लिखतु
rooms_err_name = अधिवासिनो नाम लिखतु

## अन्यदोषाः।

rooms_err_no_renter = अयम् अधिवासी इदानीं नोपलब्धः
rooms_err_no_document = अयं प्रलेख इदानीं नोपलब्धः
rooms_err_no_phone = इयं दूरभाषसङ्ख्या इदानीं नोपलब्धा
rooms_err_no_room = अयं कक्ष इदानीं नोपलब्धः
rooms_err_no_stay = अयं निवास इदानीं नोपलब्धः
rooms_err_no_rent_change = इदं भाटकपरिवर्तनम् इदानीं नोपलब्धम्
rooms_err_no_adjustment = इदं समायोजनम् इदानीं नोपलब्धम्
rooms_err_no_file = इयं सञ्चिका इदानीं नोपलब्धा
rooms_err_billing_order = देयान्तमासो देयारम्भमासात् पूर्वं न भवितुम् अर्हति
rooms_err_room_missing = कक्षः { $code } नोपलब्धः
rooms_err_not_rentable = कक्षः { $code } भाटकार्थं नास्ति{ $hint ->
    [settings] । पूर्वं कक्षव्यवस्थायाम् एतत् परिवर्तयतु।
   *[none] { "" }
}
rooms_err_pick_room = कक्षं चिनोतु
rooms_err_already_lives = { $name } पूर्वमेव कक्षे { $code } निवसति
rooms_err_end_before_start = अन्तिमदिनाङ्क आरम्भदिनाङ्कात् पूर्वमस्ति
rooms_err_ongoing = अस्मिन् कक्षे एतस्य निवासः पूर्वमेव प्रचलति
rooms_err_ended = अयं निवासः पूर्वमेव समाप्तः
rooms_err_move_out_before = प्रस्थानदिनाङ्क आगमनात् पूर्वमस्ति
rooms_err_old_billed = पूर्वकक्षस्य देयं { month_year } पर्यन्तं गणितम्। नूतनकक्षस्य देयम् अग्रिमात् कस्माच्चिन् मासाद् आरभताम्, अथवा पूर्वकक्षस्य अन्तिमदेयमासं लिखतु।
rooms_err_pick_target = यस्मिन् कक्षे गच्छति तं चिनोतु
rooms_err_same_room = अन्यं कक्षं चिनोतु
rooms_err_moving_before = स्थानान्तरणदिनाङ्क आगमनात् पूर्वमस्ति
rooms_err_effective_before = प्रभावी मासो निवासस्य देयारम्भमासात् पूर्वं न भवितुम् अर्हति
rooms_err_adjustment_kind = विशेषभाटकं समायोजनं वा चिनोतु
rooms_err_override_exists = { month_year } मासस्य विशेषभाटकं पूर्वमेवास्ति। परिवर्तनार्थं पूर्वं तद् अपाकरोतु।
rooms_err_dob_future = जन्मदिनाङ्को भविष्यति अस्ति
rooms_err_age_whole = आयुः पूर्णाङ्कः स्यात्
rooms_err_age_range = आयुः 0 तः 130 मध्ये स्यात्
rooms_err_phones_max = एकस्याधिवासिनोऽधिकतमं { $max } दूरभाषसङ्ख्या भवितुम् अर्हन्ति
rooms_err_document_type = प्रलेखप्रकारं चिनोतु
rooms_err_document_name = प्रलेखनाम लिखतु (यथा वाहनचालनानुज्ञप्तिः)
rooms_err_files_max = एकस्मिन् प्रलेखे अधिकतमं { $max } सञ्चिका भवितुम् अर्हन्ति
rooms_err_cannot_delete = { $name } विलोपयितुं न शक्यते: एतस्य { $list } सन्ति। येषाम् अधिवासिनां निवासाः, प्रदानानि, समायोजनानि, प्रलेखाः, चित्राणि अशून्यारम्भिकशेषो वा सन्ति, ते विलोपयितुं न शक्यन्ते।
rooms_blocker = { $what ->
    [stay] { $count ->
        [1] { $count } निवासः
        [2] { $count } निवासौ
       *[other] { $count } निवासाः
    }
    [payment] { $count ->
        [1] { $count } प्रदानम्
        [2] { $count } प्रदाने
       *[other] { $count } प्रदानानि
    }
    [adjustment] { $count ->
        [1] { $count } समायोजनम्
        [2] { $count } समायोजने
       *[other] { $count } समायोजनानि
    }
    [document] { $count ->
        [1] { $count } प्रलेखः
        [2] { $count } प्रलेखौ
       *[other] { $count } प्रलेखाः
    }
   *[file] { $count ->
        [1] { $count } उपारोपितसञ्चिका
        [2] { $count } उपारोपितसञ्चिके
       *[other] { $count } उपारोपितसञ्चिकाः
    }
}
rooms_blocker_opening = { $amount } आरम्भिकशेषः

## सूचनाः: प्रत्येकस्य `$action` स्ववाक्यम्।

rooms_done = { $action ->
    [room_update] कक्षः { $room } अद्यतितः
    [assign] कक्षे { $room } निवास आरब्धः
    [assign_new] नवाधिवासी योजितः, कक्षे { $room } निवास आरब्धः
    [stay_update] कक्षस्य { $room } निवासः सम्पादितः
    [stay_end] कक्षस्य { $room } निवासः समाप्तः
    [transfer] कक्षे { $room } स्थानान्तरितः
    [stay_delete] निवासो विलोपितः
    [rent_change_set] भाटकपरिवर्तनं रक्षितम्
    [rent_change_delete] भाटकपरिवर्तनम् अपाकृतम्
    [adjustment_add] समायोजनं योजितम्
    [adjustment_delete] समायोजनं विलोपितम्
    [renter_create] अधिवासी योजितः
    [renter_update] अधिवासिविवरणम् अद्यतितम्
    [renter_delete] अधिवासी विलोपितः
    [phone_add] दूरभाषसङ्ख्या योजिता
    [phone_update] दूरभाषसङ्ख्याद्यतिता
    [phone_primary] मुख्यदूरभाषसङ्ख्या परिवर्तिता
    [phone_delete] दूरभाषसङ्ख्यापाकृता
    [document_add] प्रलेखो योजितः
    [document_delete] प्रलेखो विलोपितः
    [photo_set] चित्रं रक्षितम्
    [photo_remove] चित्रम् अपाकृतम्
    [file_add] सञ्चिका योजिता
    [file_delete] सञ्चिकापाकृता
   *[other] परिवर्तनं रक्षितम्
}
rooms_nothing_changed = किमपि न परिवर्तितम्।
rooms_already_primary = इयं पूर्वमेव मुख्यसङ्ख्यास्ति।

## नामानि।

room_state = { $state ->
    [occupied] पूर्णः
    [vacant] रिक्तः
   *[not_rentable] भाटकार्थं न
}
rooms_before_records = अभिलेखेभ्यः पूर्वम्
rooms_now = सम्प्रति
document_type = { $kind ->
    [aadhaar] आधारः
    [pan] पैन् पत्रम्
    [voter_id] मतदातृपरिचयपत्रम्
   *[other] अन्यत्
}

## पृष्ठं, मानचित्रं सारणी च (`views/rooms.rs`, `views/rooms/plan.rs`)।

rooms_mode = { $mode ->
    [plan] मानचित्रम्
    [renters] { common_renters }
    [activity] गतिविधिः
   *[rooms] { header_rooms }
}
rooms_none = कोऽपि नास्ति
rooms_of_rentable = भाटकयोग्यकक्षेषु
rooms_renters_now = वर्तमानाधिवासिनः
rooms_rent_agreed = { rent_per_month } निर्धारितम्
room_name = कक्षः { $code }
rooms_filter_label = कक्षान् शोधयतु
rooms_filter = { $filter ->
    [vacant] रिक्ताः
    [occupied] पूर्णाः
    [not_rentable] भाटकार्थं न
   *[all] सर्वे
}
rooms_table_empty = अत्र कक्षो नास्ति
rooms_table_empty_hint = अनेन शोधनेन कोऽपि कक्षो न मेलति।
rooms_col_room = कक्षः
rooms_col_status = स्थितिः
plan_load_failed = कक्षा न प्राप्ताः
plan_hint = उद्घाटनाय कक्षं नुदतु
plan_undrawn = मानचित्रे न:
plan_floor = { $floor ->
    [0] भूतलम्
    [1] प्रथमतलम्
   *[other] तलम् { $floor }
}
plan_floor_count = { $rooms } कक्षाः · { $vacant } रिक्ताः
plan_fixture = { $kind ->
    [bath] स्नानगृहम्
    [wc] शौचालयः
    [kitchen] पाकशाला
    [puja] पूजाकक्षः
    [stairs] सोपानम्
    [entrance] प्रवेशद्वारम्
   *[open] { $label }
}
