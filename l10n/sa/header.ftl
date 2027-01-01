### शीर्षपट्टिका (`components/app_header.rs`)।

header_ledger = लेखा
header_rooms = कक्षाः
# उभयभाषयोः, येन कस्यामपि भाषायां पठितुं शक्येत।
header_language = भाषा · Language
header_theme = वर्णविन्यासः
theme_option = { $theme ->
    [light] उज्ज्वलः
    [dark] श्यामः
   *[system] यन्त्रानुसारम्
}
header_account = खातम्
header_access = अधिकारः
header_manage_users = उपयोक्तृप्रबन्धनम्
header_audit_logs = लेखापरीक्षा
header_sign_out = निर्गमः

## उपयोक्तुः स्वपरिचयः (`components/account_menu.rs`)।

account_edit_name = नाम परिवर्तयतु
account_name = नाम
account_from_google = गूगलतः स्वीकरोतु
account_photo = चित्रम्
account_page = खातव्यवस्था
account_sign_in_again = गूगलद्वारा पुनः प्रवेशः
account_name_saved = नाम परिवर्तितम्।
account_synced = { $field ->
    [image] गूगलतश्चित्रं स्वीकृतम्।
   *[name] गूगलतो नाम स्वीकृतम्।
}
account_err_name_empty = नाम लिखतु।
account_err_name_long = अधिकतमं { $max } अक्षराणि लिखतु।
account_err_sign_in_again = परिचयदानात् पूर्वं गूगल पुनः प्रवेशम् अपेक्षते।
account_err_not_connected = इदं खातं गूगलेन न संयुक्तम्। खातव्यवस्थायां योजयतु।
account_err_no_field = { $field ->
    [image] भवतो गूगलखाते चित्रं नास्ति।
   *[name] भवतो गूगलखाते नाम नास्ति।
}
