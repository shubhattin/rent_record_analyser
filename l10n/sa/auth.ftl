### प्रवेशो “नाधिकारः” च पटलौ (`components/auth_screens.rs`,
### `features/auth.rs`)।

auth_google = गूगलद्वारा प्रवेशः
auth_no_access = अद्यावधि अधिकारो नास्ति
    .before = { "" }
    .after = { " " }इत्यनेन प्रवेशो जातः, परम् अत्राधिकारो नास्ति।
auth_switch_account = अन्यखातेन प्रवेशः
auth_error = { $kind ->
    [access_denied] प्रवेशो निरस्तः।
   *[other] प्रवेशो विफलः ({ $text })। पुनः प्रयतताम्।
}
auth_err_signed_out = भवान् निर्गतोऽस्ति।
auth_err_unreachable = प्रवेशसेवया सम्पर्को न जातः, पुनः प्रयतताम्।
