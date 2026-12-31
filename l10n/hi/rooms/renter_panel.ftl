### किरायेदार-पटल और उसके संवाद (`views/rooms/renter_panel.rs`)।

renter_load_failed = किरायेदार प्राप्त नहीं हो सका
renter_pick = किरायेदार चुनें
    .hint = उनका विवरण, प्रलेख और वे कहाँ-कहाँ रहे, यहाँ दिखेगा।
renter_none = किरायेदार नहीं मिला
    .hint = संभवतः हटाया जा चुका है।

## विवरण।

renter_born = जन्म
renter_about_age = लगभग { $age }
renter_not_here = अभी यहाँ नहीं रहते
renter_added_by = { $date } को { $name } द्वारा जोड़ा गया
renter_added_someone = किसी
renter_actions = किरायेदार की क्रियाएँ
renter_edit = विवरण संपादन
    .text = केवल नाम आवश्यक है। जन्मतिथि हो तो आयु उसी से निकलती है।
renter_updated = किरायेदार अद्यतित
renter_photo = चित्र
renter_photo_of = { $name } का चित्र
renter_photo_open = चित्र खोलें
renter_photo_add = चित्र जोड़ें
renter_photo_change = चित्र बदलें
renter_photo_remove = चित्र हटाएँ
renter_their_photo = इनका चित्र
renter_no_storage = इस सर्वर पर संचिका-भंडार स्थापित नहीं है, इसलिए चित्र और संचिकाएँ उपारोपित नहीं हो सकतीं।
renter_open_room = कक्ष खोलें
renter_no_stays = अभी कोई कक्ष आवंटित नहीं। मानचित्र पर रिक्त कक्ष चुनकर वहाँ इन्हें जोड़ें।

## दूरभाष क्रमांक।

renter_phones = दूरभाष क्रमांक
renter_no_phones = अभी कोई दूरभाष क्रमांक नहीं।
phone_primary = मुख्य
phone_primary_failed = मुख्य क्रमांक नहीं बनाया जा सका
phone_add = क्रमांक जोड़ें
    .title = दूरभाष क्रमांक जोड़ें
    .text = इनका अथवा परिवार के किसी सदस्य का। सूचियों में मुख्य क्रमांक दिखता है।
phone_added = दूरभाष क्रमांक जोड़ा गया
phone_edit = क्रमांक संपादन
    .title = दूरभाष क्रमांक संपादन
    .text = सूचियों में मुख्य क्रमांक दिखता है।
phone_updated = दूरभाष क्रमांक अद्यतित
phone_remove = क्रमांक हटाएँ
    .title = यह दूरभाष क्रमांक हटाएँ?
    .text = । यदि यह मुख्य क्रमांक है तो अगला क्रमांक मुख्य बन जाएगा।
phone_removed = दूरभाष क्रमांक हटाया गया

## देय और बकाया।

renter_billing = देय और बकाया
renter_settled = चुकता
renter_due = बकाया
renter_up_to = { $month } तक
renter_charged = समस्त देय
renter_paid = प्रदत्त
renter_paid_pending = प्रदत्त, अनुमोदन लंबित
renter_due_months = जिन मासों का पूरा भुगतान शेष है
renter_due_more = और { $count } पुराने मास
renter_due_left = { $total } में से { $left } शेष
renter_due_unpaid = { $amount } अप्रदत्त

## विशेष किराया और समायोजन।

renter_adjustments = विशेष किराया और समायोजन
renter_no_adjustments = कोई नहीं। निर्धारित किराया ही देय है।
adjustment_kind = { $kind ->
    [override] विशेष किराया
   *[adjustment] समायोजन
}
adjustment_choice = { $kind ->
    [override] विशेष किराया: एक मास का किराया बदलता है
   *[adjustment] समायोजन (±): अतिरिक्त राशि अथवा छूट
}
adjustment_hint = { $kind ->
    [override] उस मास का पूरा किराया, इनके सभी कक्ष मिलाकर। ₹0 का अर्थ पूरी छूट।
   *[adjustment] किराये के ऊपर: अतिरिक्त राशि के लिए 500, छूट के लिए -500।
}
adjustment_summary = { $month } का { adjustment_kind } { $amount }
adjustment_add = समायोजन जोड़ें
    .text = किसी एक मास के देय में परिवर्तन। स्थायी परिवर्तन के लिए इनके कक्ष पर “किराया बदलें” का प्रयोग करें।
adjustment_added = समायोजन जोड़ा गया
adjustment_month = मास
adjustment_reason_hint = जैसे आधा मास यहाँ नहीं थे
adjustment_delete = समायोजन हटाएँ
    .title = यह समायोजन हटाएँ?
    .text = । इनका देय तदनुसार बदल जाएगा।
adjustment_deleted = समायोजन विलोपित

## प्रलेख और संचिकाएँ।

renter_no_documents = अभी कोई प्रलेख नहीं।
document_of = { $title } – { $name }
document_add = प्रलेख जोड़ें
    .title = प्रलेख जोड़ें
    .text = पहले प्रलेख जोड़ें, फिर उसके चित्र (आगे और पीछे के) अथवा PDF उपारोपित करें।
document_added = प्रलेख जोड़ा गया
document_added_next = { $done }। अब इसके चित्र अथवा PDF जोड़ें।
document_name = प्रलेख का नाम
    .placeholder = जैसे वाहन-चालन अनुज्ञप्ति
document_number_hint = जैसा उस पर छपा है
document_delete = प्रलेख हटाएँ
    .title = यह प्रलेख हटाएँ?
    .text = { " " }और इसकी सभी संचिकाएँ स्थायी रूप से हट जाएँगी।
document_deleted = प्रलेख विलोपित
file_of = { $title } की एक संचिका
file_open = खोलें ({ $size })
file_add = चित्र अथवा PDF जोड़ें
file_add_page = एक और पृष्ठ जोड़ें
file_remove = संचिका हटाएँ
    .title = यह संचिका हटाएँ?
    .before = { "" }
    .after = { " " }स्थायी रूप से हट जाएगी।
file_removed = संचिका हटाई गई

## किरायेदार को हटाना।

renter_danger = सावधान
    .text = इस किरायेदार से कोई निवास, भुगतान, समायोजन अथवा प्रलेख नहीं जुड़ा है। हटाने पर विवरण स्थायी रूप से मिट जाएगा।
renter_delete = किरायेदार हटाएँ
    .title = { $name } को हटाएँ?
    .text = इससे पूरा विवरण (नाम, दूरभाष, आयु, टिप्पणी और आरंभिक शेष) स्थायी रूप से मिट जाएगा और लौटाया नहीं जा सकेगा। केवल भूल से जोड़े गए किरायेदार हटाएँ।
renter_delete_blocked = { $name } को हटाया नहीं जा सकता: इनके { $list } हैं। जिन्हें कभी कक्ष मिला हो अथवा जिनके भुगतान, समायोजन, प्रलेख, चित्र अथवा शून्येतर आरंभिक शेष हों, उन्हें हटाया नहीं जा सकता, ताकि आँकड़े न खोएँ।
renter_deleted = किरायेदार हटाया गया
