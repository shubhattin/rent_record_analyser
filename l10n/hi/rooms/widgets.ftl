### कक्ष-पृष्ठ के साझा प्रपत्र-क्षेत्र, भाड़ा-पाठ और चित्र काटने / उपारोपण का संवाद
### (`views/rooms/widgets.rs`, `assets/cropper.js`)।

## क्षेत्र।

field_occupants = निवासी-संख्या
field_address_hint = स्थायी / गृह पता
field_name_hint = पूरा नाम
field_phone = दूरभाष
field_phone_label_hint = जैसे स्वयं, पत्नी, WhatsApp
field_phone_number = दूरभाष क्रमांक
field_phone_note = विवरण / टिप्पणी
field_phone_note_hint = जैसे पत्नी, पुत्र, WhatsApp, कार्यालय
field_set_primary = मुख्य क्रमांक बनाएँ
field_is_primary = यह इनका मुख्य क्रमांक है।
field_primary = मुख्य क्रमांक
field_dob = जन्मतिथि
field_age = आयु
field_age_hint = यदि जन्मतिथि ज्ञात न हो
field_opening = आरंभिक देय शेष
field_opening_hint = पहले का देय शेष (+), अथवा अग्रिम राशि (−)। ₹0 के लिए रिक्त छोड़ें।

## भाड़ा और शेष।

rent_per_month = { $amount }/मास
rent_started = आरंभ में { rent_per_month }
rent_from = { $month } से: { rent_per_month }
rent_remove_change = भाड़ा-परिवर्तन हटाएँ
billed_from = { $start } से देय
billed_between = { $start } – { $end } तक देय
balance_due = { $amount } शेष
balance_credit = { $amount } अग्रिम

## उपारोपण और चित्र काटने का संवाद।

upload_action = उपारोपण
upload_done = उपारोपित
upload_camera = कैमरा
    .title = कैमरे से चित्र लें
cropper_flip = कैमरा पलटें
cropper_snap = चित्र लें
cropper_camera_hint = विषय को सामने रखकर “चित्र लें” दबाएँ, फिर काटकर उपारोपित करें।
cropper_retake = पुनः लें
    .title = चित्र पुनः लें
cropper_left = बाएँ
    .title = बाएँ घुमाएँ
cropper_right = दाएँ
    .title = दाएँ घुमाएँ
cropper_aspect = { $aspect ->
    [square] वर्ग
    [card] पहचान-पत्र
    [page] पृष्ठ
   *[free] मुक्त
}
cropper_whole = पूरा चित्र
cropper_crop_hint = खिसकाने के लिए चौखटा खींचें, आकार परिवर्तित करने के लिए कोने। चित्र संपीड़ित WebP में सहेजा जाता है।
cropper_pdf_hint = PDF यथावत उपारोपित होते हैं (अधिकतम 4 MB)।
cropper_resume = कैमरा पुनः चलाएँ
cropper_choose_file = इसके स्थान पर संचिका चुनें
cropper_err_heic = यह ब्राउज़र HEIC/HEIF चित्र नहीं खोल सकता। कैमरा बटन का प्रयोग करें, अथवा चित्र को JPEG, PNG अथवा WebP में भेजें।
cropper_err_tiff = यह ब्राउज़र TIFF चित्र नहीं खोल सकता। पहले उसे JPEG, PNG अथवा WebP में रूपांतरित करें।
cropper_err_decode = यह चित्र यहाँ नहीं खुल सका। JPEG, PNG, WebP, AVIF, GIF अथवा BMP चित्र चुनें।
cropper_err_convert = यह ब्राउज़र चित्र को रूपांतरित नहीं कर सका। दूसरे ब्राउज़र में प्रयास करें।
cropper_err_too_large = संपीड़न के पश्चात भी चित्र बहुत बड़ा है।
cropper_err_denied = आप यहाँ उपारोपण नहीं कर सकते। पुनः प्रवेश करें?
cropper_err_failed = उपारोपण विफल, पुनः प्रयास करें।
cropper_err_photo_not_pdf = PDF नहीं, चित्र चुनें।
cropper_err_pdf_too_large = यह PDF 4 MB से बड़ी है। पहले उसे संपीड़ित करें, अथवा पृष्ठों के चित्र उपारोपित करें।
cropper_err_pick_photo = चित्र चुनें।
cropper_err_pick_photo_or_pdf = चित्र अथवा PDF चुनें।
cropper_err_camera_denied = कैमरे की अनुमति नहीं मिली। अनुमति दें अथवा संचिका चुनें।
cropper_err_camera_none = कोई कैमरा उपलब्ध नहीं। संचिका चुनें।
cropper_err_camera_failed = कैमरा आरंभ नहीं हो सका ({ $detail })। संचिका चुनें।
cropper_err_snap = चित्र नहीं लिया जा सका। पुनः प्रयास करें।
cropper_err_paused = अनुप्रयोग पृष्ठभूमि में होने से कैमरा रुक गया।
