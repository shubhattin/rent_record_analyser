### कक्षपृष्ठस्य साझाप्रपत्रक्षेत्राणि, भाटकपाठः, चित्रकर्तनोपारोपणसंवादश्च
### (`views/rooms/widgets.rs`, `assets/cropper.js`)।

## क्षेत्राणि।

field_occupants = निवासिसङ्ख्या
field_address_hint = स्थायी गृहसङ्केतः
field_name_hint = पूर्णनाम
field_phone = दूरभाषः
field_phone_label_hint = यथा स्वयम्, पत्नी, WhatsApp
field_phone_number = दूरभाषसङ्ख्या
field_phone_note = विवरणं टिप्पणी वा
field_phone_note_hint = यथा पत्नी, पुत्रः, WhatsApp, कार्यालयः
field_set_primary = मुख्यसङ्ख्यां करोतु
field_is_primary = इयम् एतस्य मुख्यसङ्ख्यास्ति।
field_primary = मुख्यसङ्ख्या
field_dob = जन्मदिनाङ्कः
field_age = आयुः
field_age_hint = यदि जन्मदिनाङ्को न ज्ञातः
field_opening = आरम्भिकदेयशेषः
field_opening_hint = पूर्वतनदेयशेषः (+), अथवा अग्रिमधनम् (−)। ₹0 कृते रिक्तं त्यजतु।

## भाटकं शेषश्च।

rent_per_month = { $amount }/मासः
rent_started = आरम्भे { rent_per_month }
rent_from = { $month } मासतः: { rent_per_month }
rent_remove_change = भाटकपरिवर्तनम् अपाकरोतु
billed_from = { $start } आरभ्य देयम्
billed_between = { $start } – { $end } पर्यन्तं देयम्
balance_due = { $amount } शेषः
balance_credit = { $amount } अग्रिमम्

## उपारोपणं चित्रकर्तनसंवादश्च।

upload_action = उपारोपणम्
upload_done = उपारोपितम्
upload_camera = चित्रकम्
    .title = चित्रकेण चित्रं गृह्णातु
cropper_flip = चित्रकं परावर्तयतु
cropper_snap = चित्रं गृह्णातु
cropper_camera_hint = विषयं पुरतः स्थापयित्वा “चित्रं गृह्णातु” नुदतु, ततः कर्तयित्वा उपारोपयतु।
cropper_retake = पुनर्गृह्णातु
    .title = चित्रं पुनर्गृह्णातु
cropper_left = वामतः
    .title = वामतो भ्रामयतु
cropper_right = दक्षिणतः
    .title = दक्षिणतो भ्रामयतु
cropper_aspect = { $aspect ->
    [square] वर्गः
    [card] परिचयपत्रम्
    [page] पृष्ठम्
   *[free] मुक्तम्
}
cropper_whole = पूर्णचित्रम्
cropper_crop_hint = चालनार्थं चतुष्कोणम् आकर्षतु, आकारपरिवर्तनार्थं कोणान्। चित्रं सम्पीडिते WebP रूपे रक्ष्यते।
cropper_pdf_hint = PDF सञ्चिका यथावद् उपारोप्यन्ते (अधिकतमं 4 MB)।
cropper_resume = चित्रकं पुनरारभताम्
cropper_choose_file = अस्य स्थाने सञ्चिकां चिनोतु
cropper_err_heic = इदं गवेषकं HEIC/HEIF चित्रम् उद्घाटयितुं न शक्नोति। चित्रकगण्डम् उपयुङ्क्ताम्, अथवा चित्रं JPEG, PNG, WebP रूपे वा प्रेषयतु।
cropper_err_tiff = इदं गवेषकं TIFF चित्रम् उद्घाटयितुं न शक्नोति। पूर्वं तद् JPEG, PNG, WebP रूपे वा रूपान्तरयतु।
cropper_err_decode = इदं चित्रम् अत्र नोद्घाटितम्। JPEG, PNG, WebP, AVIF, GIF, BMP चित्रं वा चिनोतु।
cropper_err_convert = इदं गवेषकं चित्रं रूपान्तरयितुं नाशक्नोत्। अन्यगवेषके प्रयतताम्।
cropper_err_too_large = सम्पीडनानन्तरमपि चित्रम् अतिबृहदस्ति।
cropper_err_denied = भवान् अत्रोपारोपयितुं न शक्नोति। पुनः प्रविशतु?
cropper_err_failed = उपारोपणं विफलम्, पुनः प्रयतताम्।
cropper_err_photo_not_pdf = PDF न, चित्रं चिनोतु।
cropper_err_pdf_too_large = इयं PDF सञ्चिका 4 MB परिमाणाद् बृहत्तरास्ति। पूर्वं तां सम्पीडयतु, अथवा पृष्ठानां चित्राणि उपारोपयतु।
cropper_err_pick_photo = चित्रं चिनोतु।
cropper_err_pick_photo_or_pdf = चित्रं PDF सञ्चिकां वा चिनोतु।
cropper_err_camera_denied = चित्रकस्यानुमतिर्न प्राप्ता। अनुमतिं ददातु सञ्चिकां वा चिनोतु।
cropper_err_camera_none = किमपि चित्रकं नोपलब्धम्। सञ्चिकां चिनोतु।
cropper_err_camera_failed = चित्रकम् आरब्धुं न शक्तम् ({ $detail })। सञ्चिकां चिनोतु।
cropper_err_snap = चित्रं ग्रहीतुं न शक्तम्। पुनः प्रयतताम्।
cropper_err_paused = अनुप्रयोगस्य पृष्ठभूमौ स्थितत्वाच्चित्रकं स्थगितम्।
