### प्रवेश और "अधिकार नहीं" पटल (`components/auth_screens.rs`,
### `features/auth.rs`)।

auth_google = गूगल द्वारा प्रवेश
auth_no_access = अभी अधिकार नहीं
    .before = { "" }
    .after = से प्रवेश हुआ है, किंतु यहाँ अधिकार नहीं है।
auth_switch_account = दूसरे खाते से प्रवेश
auth_error = { $kind ->
    [access_denied] प्रवेश निरस्त किया गया।
   *[other] प्रवेश विफल ({ $text })। पुनः प्रयास करें।
}
auth_err_signed_out = आप निर्गत हो चुके हैं।
auth_err_unreachable = प्रवेश-सेवा से संपर्क नहीं हो सका, पुनः प्रयास करें।
