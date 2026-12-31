### प्रवेशो “नाधिकारः” च पटलौ (`components/auth_screens.rs`,
### `features/auth.rs`)।

auth_google = गूगलद्वारा प्रवेशः
auth_or = अथवा
auth_identifier = वैद्युतपत्रम् उपयोक्तृनाम वा
auth_password = कूटपदम्
auth_signing_in = प्रवेशो जायते…
auth_sign_in = प्रवेशः
auth_no_access = अद्यावधि अधिकारो नास्ति
    .before = { "" }
    .after = { " " }इत्यनेन प्रवेशो जातः, परम् अत्राधिकारो नास्ति।
auth_switch_account = अन्यखातेन प्रवेशः
auth_error = { $kind ->
    [too_many_attempts] अत्यधिकाः प्रयासाः। 10 सेकण्ड् प्रतीक्ष्य पुनः प्रयतताम्।
    [invalid_credentials] वैद्युतपत्रम्, उपयोक्तृनाम कूटपदं वा न शुद्धम्।
    [auth_unavailable] प्रवेशसेवा सम्प्रति नोपलब्धा। किञ्चित् क्षणानन्तरं पुनः प्रयतताम्।
    [email_not_verified] वैद्युतपत्रम् अद्यावधि न सत्यापितम्।
   *[other] प्रवेशो विफलः ({ $text })
}
auth_err_signed_out = भवान् निर्गतोऽस्ति।
auth_err_unreachable = प्रवेशसेवया सम्पर्को न जातः, पुनः प्रयतताम्।
