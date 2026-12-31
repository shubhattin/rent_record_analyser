### रोका गया / सौंपा गया किराया (`features/holds.rs`, `views/holds.rs`)।

hold_kind = { $kind ->
    [settled] हस्तांतरित
   *[held] धारित
}
hold_done = { hold_kind }: { month_year } का { $amount }
hold_err_missing = यह प्रविष्टि अब उपलब्ध नहीं।
hold_err_holder = चुनें कि राशि किसके पास है
hold_err_kind = धारित अथवा हस्तांतरित चुनें
hold_err_date = मान्य तिथि भरें
hold_err_month = यह राशि किस मास की है, चुनें

## पत्रक और उसके संवाद (`views/holds.rs`)।

holds_title = धारित किराया
holds_intro_all = किरायेदारों से प्राप्त वह किराया जो अभी संग्राहक के पास है अथवा सौंपा जा चुका है।
holds_intro_own = वह किराया जो आपने अपने पास रखा अथवा सौंप दिया।
holds_held = { $amount } धारित
holds_extra = { $amount } अधिक हस्तांतरित
holds_all_settled = सब हस्तांतरित (₹0 धारित)
holds_current = अभी धारित: { $amount }
holds_current_own = अभी आपके पास: { $amount }
holds_empty = अभी कोई धारित किराया अंकित नहीं।
holds_me = मैं ({ $name })
holds_kind = प्रकार
holds_collector = संग्राहक
holds_record = अंकित करें
holds_record_admin = धारण / हस्तांतरण अंकित करें
holds_record_own = धारण अंकित करें
holds_record_title = धारित किराया अंकित करें
holds_record_intro_admin = किरायेदारों से प्राप्त वह किराया जो रख लिया गया, अथवा आगे स्वामी को सौंपा गया।
holds_record_intro_own = किरायेदारों से प्राप्त वह किराया जो आपने अपने पास रखा। सौंपने पर उसे प्रशासक अंकित करते हैं।
holds_notes_hint = जैसे व्यय हेतु रखी राशि / UPI से सौंपी
holds_recorded = प्रविष्टि अंकित
holds_err_admin_handover = हस्तांतरण केवल प्रशासक अंकित कर सकते हैं।
holds_err_collector = सूची से संग्राहक चुनें
holds_delete = प्रविष्टि हटाएँ
holds_delete_title = यह प्रविष्टि हटाएँ?
holds_delete_warning = { " " }— यह स्थायी रूप से हट जाएगी और धारित राशि तदनुसार बदल जाएगी।
holds_deleted = प्रविष्टि विलोपित
