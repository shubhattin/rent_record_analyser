### शीर्ष-पट्टी (`components/app_header.rs`)।

header_ledger = लेखा
header_rooms = कक्ष
# दोनों भाषाओं में, जिससे किसी भी भाषा में पढ़ा जा सके।
header_language = भाषा · Language
header_theme = रंग-रूप
theme_option = { $theme ->
    [light] उज्ज्वल
    [dark] श्याम
   *[system] यंत्रानुसार
}
header_account = खाता
header_access = अधिकार
header_manage_users = उपयोक्ता-प्रबंधन
header_audit_logs = लेखापरीक्षा
header_sign_out = निर्गम

## उपयोक्ता का अपना परिचय (`components/account_menu.rs`)।

account_edit_name = नाम बदलें
account_name = नाम
account_from_google = गूगल से लें
account_photo = चित्र
account_page = खाता-व्यवस्था
account_sign_in_again = गूगल द्वारा पुनः प्रवेश
account_name_saved = नाम परिवर्तित हुआ।
account_synced = { $field ->
    [image] गूगल से चित्र लिया गया।
   *[name] गूगल से नाम लिया गया।
}
account_err_name_empty = नाम भरें।
account_err_name_long = अधिकतम { $max } अक्षर लिखें।
account_err_sign_in_again = परिचय देने से पूर्व गूगल पुनः प्रवेश चाहता है।
account_err_not_connected = यह खाता गूगल से संबद्ध नहीं है। खाता-व्यवस्था में जोड़ें।
account_err_no_field = { $field ->
    [image] आपके गूगल खाते में चित्र नहीं है।
   *[name] आपके गूगल खाते में नाम नहीं है।
}
