### प्रवेश और "अधिकार नहीं" पटल (`components/auth_screens.rs`,
### `features/auth.rs`)।

auth_google = गूगल द्वारा प्रवेश
auth_or = अथवा
auth_identifier = ईमेल अथवा उपयोक्ता-नाम
auth_password = कूटपद
auth_signing_in = प्रवेश हो रहा है…
auth_sign_in = प्रवेश
auth_no_access = अभी अधिकार नहीं
    .before = { "" }
    .after = से प्रवेश हुआ है, किंतु यहाँ अधिकार नहीं है।
auth_switch_account = दूसरे खाते से प्रवेश
auth_error = { $kind ->
    [too_many_attempts] अत्यधिक प्रयास। 10 सेकंड रुककर पुनः प्रयास करें।
    [invalid_credentials] ईमेल, उपयोक्ता-नाम अथवा कूटपद अशुद्ध है।
    [auth_unavailable] प्रवेश-सेवा अभी उपलब्ध नहीं है। कुछ क्षण पश्चात पुनः प्रयास करें।
    [email_not_verified] ईमेल अभी सत्यापित नहीं है।
   *[other] प्रवेश विफल ({ $text })
}
auth_err_signed_out = आप निर्गत हो चुके हैं।
auth_err_unreachable = प्रवेश-सेवा से संपर्क नहीं हो सका, पुनः प्रयास करें।
