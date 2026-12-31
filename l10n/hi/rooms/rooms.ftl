### कक्ष, किरायेदार, निवास और प्रलेख: `features/rooms.rs` की जाँच और सूचनाएँ।

## त्रुटियों में क्षेत्रों के नाम।

rooms_field = { $what ->
    [usage] उपयोग
    [notes] टिप्पणी
    [default_rent] मानक किराया
    [monthly_rent] मासिक किराया
    [deposit] प्रतिभूति राशि
    [start_date] आरंभ-तिथि
    [billing_start] देय-आरंभ मास
    [end_date] अंतिम तिथि
    [billing_end] देय-अंत मास
    [move_out] प्रस्थान-तिथि
    [last_billed] अंतिम देय मास
    [moving_date] स्थानांतरण-तिथि
    [old_room_end] पुराने कक्ष का अंतिम देय मास
    [new_room_start] नए कक्ष का प्रथम देय मास
    [effective_month] प्रभावी मास
    [new_rent] नया मासिक किराया
    [reason] कारण
    [month] मास
    [override_rent] विशेष किराया
    [adjustment_amount] समायोजन राशि
    [dob] जन्मतिथि
    [address] पता
    [opening_balance] आरंभिक शेष
    [phone_label] दूरभाष-विवरण
    [name] नाम
    [number] क्रमांक
    [rent] किराया
   *[date] तिथि
}
rooms_err_too_long = { rooms_field }: अधिकतम { $max } अक्षर
rooms_err_invalid = मान्य { rooms_field } भरें
rooms_err_required = { rooms_field } भरें
rooms_err_money_whole = { rooms_field }: पूर्ण रुपये भरें
rooms_err_money_range = { rooms_field }: { $min } से { $max } के बीच भरें
rooms_err_money_zero = { rooms_field }: ₹0 मान्य नहीं
rooms_err_occupants_whole = निवासी-संख्या पूर्ण संख्या हो
rooms_err_occupants_range = निवासी-संख्या 1 से { $max } के बीच हो
rooms_err_phone = मान्य दूरभाष क्रमांक भरें
rooms_err_phone_required = दूरभाष क्रमांक भरें
rooms_err_name = किरायेदार का नाम भरें

## अन्य त्रुटियाँ।

rooms_err_no_renter = यह किरायेदार अब उपलब्ध नहीं
rooms_err_no_document = यह प्रलेख अब उपलब्ध नहीं
rooms_err_no_phone = यह दूरभाष क्रमांक अब उपलब्ध नहीं
rooms_err_no_room = यह कक्ष अब उपलब्ध नहीं
rooms_err_no_stay = यह निवास अब उपलब्ध नहीं
rooms_err_no_rent_change = यह किराया-परिवर्तन अब उपलब्ध नहीं
rooms_err_no_adjustment = यह समायोजन अब उपलब्ध नहीं
rooms_err_no_file = यह संचिका अब उपलब्ध नहीं
rooms_err_billing_order = देय-अंत मास देय-आरंभ मास से पहले नहीं हो सकता
rooms_err_room_missing = कक्ष { $code } उपलब्ध नहीं
rooms_err_not_rentable = कक्ष { $code } किराये हेतु नहीं है{ $hint ->
    [settings] । पहले कक्ष की व्यवस्था में इसे बदलें।
   *[none] { "" }
}
rooms_err_pick_room = कक्ष चुनें
rooms_err_already_lives = { $name } पहले से कक्ष { $code } में रहते हैं
rooms_err_end_before_start = अंतिम तिथि आरंभ-तिथि से पहले है
rooms_err_ongoing = इस कक्ष में इनका निवास पहले से चल रहा है
rooms_err_ended = यह निवास पहले ही समाप्त हो चुका है
rooms_err_move_out_before = प्रस्थान-तिथि आगमन से पहले है
rooms_err_old_billed = पुराने कक्ष का देय { month_year } तक लग चुका है। नए कक्ष का देय आगे के किसी मास से आरंभ करें, अथवा पुराने कक्ष का अंतिम देय मास भरें।
rooms_err_pick_target = वह कक्ष चुनें जिसमें वे जा रहे हैं
rooms_err_same_room = कोई दूसरा कक्ष चुनें
rooms_err_moving_before = स्थानांतरण-तिथि आगमन से पहले है
rooms_err_effective_before = प्रभावी मास निवास के देय-आरंभ मास से पहले नहीं हो सकता
rooms_err_adjustment_kind = विशेष किराया अथवा समायोजन चुनें
rooms_err_override_exists = { month_year } का विशेष किराया पहले से है। बदलने के लिए पहले उसे हटाएँ।
rooms_err_dob_future = जन्मतिथि भविष्य की है
rooms_err_age_whole = आयु पूर्ण संख्या हो
rooms_err_age_range = आयु 0 से 130 के बीच हो
rooms_err_phones_max = एक किरायेदार के अधिकतम { $max } दूरभाष क्रमांक हो सकते हैं
rooms_err_document_type = प्रलेख का प्रकार चुनें
rooms_err_document_name = प्रलेख का नाम लिखें (जैसे वाहन-चालन अनुज्ञप्ति)
rooms_err_files_max = एक प्रलेख में अधिकतम { $max } संचिकाएँ हो सकती हैं
rooms_err_cannot_delete = { $name } को हटाया नहीं जा सकता: इनके { $list } हैं। जिन किरायेदारों के निवास, भुगतान, समायोजन, प्रलेख, चित्र अथवा शून्येतर आरंभिक शेष हों, उन्हें हटाया नहीं जा सकता।
rooms_blocker = { $what ->
    [stay] { $count } निवास
    [payment] { $count } भुगतान
    [adjustment] { $count } समायोजन
    [document] { $count } प्रलेख
   *[file] { $count ->
        [one] { $count } उपारोपित संचिका
       *[other] { $count } उपारोपित संचिकाएँ
    }
}
rooms_blocker_opening = { $amount } आरंभिक शेष

## सूचनाएँ: प्रत्येक `$action` का अपना वाक्य।

rooms_done = { $action ->
    [room_update] कक्ष { $room } अद्यतित
    [assign] कक्ष { $room } में निवास आरंभ
    [assign_new] नया किरायेदार जुड़ा, कक्ष { $room } में निवास आरंभ
    [stay_update] कक्ष { $room } का निवास संपादित
    [stay_end] कक्ष { $room } का निवास समाप्त
    [transfer] कक्ष { $room } में स्थानांतरित
    [stay_delete] निवास हटाया गया
    [rent_change_set] किराया-परिवर्तन सहेजा गया
    [rent_change_delete] किराया-परिवर्तन हटाया गया
    [adjustment_add] समायोजन जोड़ा गया
    [adjustment_delete] समायोजन हटाया गया
    [renter_create] किरायेदार जोड़ा गया
    [renter_update] किरायेदार का विवरण अद्यतित
    [renter_delete] किरायेदार हटाया गया
    [phone_add] दूरभाष क्रमांक जोड़ा गया
    [phone_update] दूरभाष क्रमांक अद्यतित
    [phone_primary] मुख्य दूरभाष क्रमांक बदला गया
    [phone_delete] दूरभाष क्रमांक हटाया गया
    [document_add] प्रलेख जोड़ा गया
    [document_delete] प्रलेख हटाया गया
    [photo_set] चित्र सहेजा गया
    [photo_remove] चित्र हटाया गया
    [file_add] संचिका जोड़ी गई
    [file_delete] संचिका हटाई गई
   *[other] परिवर्तन सहेजा गया
}
rooms_nothing_changed = कुछ नहीं बदला।
rooms_already_primary = यह पहले से मुख्य क्रमांक है।

## नाम।

room_state = { $state ->
    [occupied] भरा
    [vacant] रिक्त
   *[not_rentable] किराये हेतु नहीं
}
rooms_before_records = अभिलेखों से पूर्व
rooms_now = अब तक
document_type = { $kind ->
    [aadhaar] आधार
    [pan] पैन कार्ड
    [voter_id] मतदाता पहचान-पत्र
   *[other] अन्य
}

## पृष्ठ, मानचित्र और सारणी (`views/rooms.rs`, `views/rooms/plan.rs`)।

rooms_mode = { $mode ->
    [plan] मानचित्र
    [renters] { common_renters }
    [activity] गतिविधि
   *[rooms] { header_rooms }
}
rooms_none = कोई नहीं
rooms_of_rentable = किराये योग्य कक्षों में से
rooms_renters_now = वर्तमान किरायेदार
rooms_rent_agreed = { rent_per_month } निर्धारित
room_name = कक्ष { $code }
rooms_filter_label = कक्ष छाँटें
rooms_filter = { $filter ->
    [vacant] रिक्त
    [occupied] भरे
    [not_rentable] किराये हेतु नहीं
   *[all] सब
}
rooms_table_empty = यहाँ कोई कक्ष नहीं
rooms_table_empty_hint = इस छँटाई से कोई कक्ष मेल नहीं खाता।
rooms_col_room = कक्ष
rooms_col_status = स्थिति
plan_load_failed = कक्ष प्राप्त नहीं हो सके
plan_hint = खोलने के लिए कक्ष दबाएँ
plan_undrawn = मानचित्र पर नहीं:
plan_floor = { $floor ->
    [0] भूतल
    [1] प्रथम तल
   *[other] तल { $floor }
}
plan_floor_count = { $rooms } कक्ष · { $vacant } रिक्त
plan_fixture = { $kind ->
    [bath] स्नानघर
    [wc] शौचालय
    [kitchen] रसोई
    [puja] पूजा
    [stairs] सीढ़ी
    [entrance] प्रवेश
   *[open] { $label }
}
