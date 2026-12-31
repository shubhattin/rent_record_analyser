### कक्ष-पटल और उसके संवाद (`views/rooms/room_panel.rs`)।

room_load_failed = कक्ष प्राप्त नहीं हो सका
room_pick_hint = मानचित्र अथवा सूची में कोई कक्ष दबाएँ: वहाँ कौन रहता है, उसका इतिहास और आप क्या बदल सकते हैं, सब दिखेगा।
room_none = ऐसा कोई कक्ष नहीं
room_none_hint = यह कक्ष (अब) उपलब्ध नहीं।
room_default_rent = मानक { $rent }
room_default_rent_hint = प्रति मास; किरायेदार जोड़ते समय स्वतः भरता है।
room_nobody = अभी यहाँ कोई नहीं रहता।
room_not_for_rent = किराये हेतु नहीं। किरायेदार जोड़ने के लिए इसे व्यवस्था में बदलें।
room_settings = व्यवस्था
    .title = कक्ष { $code } की व्यवस्था
    .text = जो कक्ष किराये हेतु नहीं हैं (स्वामी का उपयोग, भंडार, …), वे रिक्त कक्षों में नहीं गिने जाते।
room_for_rent = किराये हेतु
room_still_occupied = यहाँ अभी लोग रहते हैं: उनके प्रस्थान तक कक्ष भरा दिखेगा।
room_usage = उपयोग
    .placeholder = जैसे भंडार, पारिवारिक उपयोग
    .hint = कक्ष किराये पर न हो तो मानचित्र पर दिखता है।
room_updated = कक्ष अद्यतित

## निवास।

stay_deposit = { $amount } प्रतिभूति
stay_people = { $count } निवासी
stay_since = { $date } से
stay_since_before = अभिलेखों से पूर्व से
stay_summary = { $name }, कक्ष { $code } ({ $period })
stay_in_room = , कक्ष { $code }
stay_earlier = पूर्व निवास
stay_actions = निवास की क्रियाएँ
stay_edit = निवास संपादन
stay_updated = निवास अद्यतित
stay_from = कब से
    .hint = रिक्त = अभिलेखों से पूर्व
stay_to = कब तक
    .hint = रिक्त = अभी भी यहीं
stay_billing_from = देय-आरंभ
    .hint = प्रथम देय मास
stay_billing_until = देय-अंत
    .hint = अंतिम देय मास। रिक्त = अभी भी देय, अथवा “कब तक” से निर्धारित।
stay_starting_rent = आरंभिक किराया
    .hint = निवास के आरंभ का किराया। आगे की वृद्धि के लिए “किराया बदलें” का प्रयोग करें।
stay_delete = निवास हटाएँ
    .title = यह निवास हटाएँ?
    .text = । यह केवल भूल से जोड़े गए निवास के लिए है; किसी के जाने पर “प्रस्थान” का प्रयोग करें।
stay_deleted = निवास विलोपित

## कक्ष में किरायेदार जोड़ना।

assign_title = कक्ष { $code } में किरायेदार जोड़ें
assign_text = सूची में से किसी को चुनें, अथवा नया नाम लिखकर जोड़ें।
assign_submit = कक्ष में जोड़ें
assign_existing = सूची में से
assign_search = नाम, दूरभाष अथवा कक्ष से खोजें…
assign_no_room = कोई कक्ष नहीं
assign_no_match = कोई मेल नहीं मिला। दूसरा नाम खोजें, अथवा नया किरायेदार जोड़ें।
assign_pick = सूची से किरायेदार चुनें
assign_start = आगमन-तिथि
    .hint = यदि वे अभिलेखों से पहले से रहते हैं तो रिक्त छोड़ें।
assign_billing_start = देय-आरंभ
    .hint = यहाँ गिना जाने वाला प्रथम देय मास (जैसे पुराने किरायेदारों के लिए दिसंबर 2026)

## किराया-परिवर्तन। पहले किरायेदार का नाम; वर्तमान किराया `middle` और `after` के बीच।

stay_change_rent = किराया बदलें
rent_change_text =
    .middle = { " " }कक्ष { $code } के{ " " }
    .after = { " " }देते हैं। नया किराया चुने हुए मास से लागू होगा; पहले के मास यथावत रहेंगे।
rent_change_from = किस मास से
rent_change_reason_hint = जैसे वार्षिक वृद्धि
rent_change_done = किराया परिवर्तित
rent_change_remove =
    .title = यह किराया-परिवर्तन हटाएँ?
    .text = । उन मासों पर पहले का किराया पुनः लागू होगा, जिससे उनका देय बदलेगा।
rent_change_removed = किराया-परिवर्तन हटाया गया

## प्रस्थान / दूसरे कक्ष में स्थानांतरण। पाठ किरायेदार के नाम के पश्चात आते हैं।

stay_move_out = प्रस्थान
move_out_text = { " " }कक्ष { $code } छोड़ रहे हैं। यह निवास इतिहास में बना रहेगा।
move_out_last_day = अंतिम दिन
move_out_last_billed = अंतिम देय मास
    .hint = रिक्त = अंतिम दिन का मास, अथवा यदि वह पहली तिथि हो तो उससे पिछला।
move_out_done = प्रस्थान अंकित
stay_transfer = दूसरे कक्ष में भेजें
transfer_text = { " " }उस दिन कक्ष { $code } छोड़ेंगे और उसी प्रतिभूति तथा निवासी-संख्या से नया निवास आरंभ होगा।
transfer_submit = स्थानांतरण
transfer_target = कक्ष { $code } · { $state ->
    [vacant] रिक्त
   *[occupied] भरा ({ $count })
}
transfer_no_room = किराये हेतु कोई दूसरा कक्ष नहीं है।
transfer_new_room = नया कक्ष
transfer_day = स्थानांतरण का दिन
transfer_old_until = पुराने कक्ष का देय कब तक
    .hint = रिक्त = नए कक्ष के प्रथम मास से पिछला मास
transfer_new_from = नए कक्ष का देय कब से
    .hint = रिक्त = स्थानांतरण का मास, अथवा पुराने कक्ष के देय के ठीक आगे का मास
transfer_same_rent = रिक्त = यथावत
transfer_done = कक्ष परिवर्तित
