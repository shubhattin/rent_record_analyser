### Form fields, rent texts and the crop / upload dialog shared by the rooms page
### (`views/rooms/widgets.rs`, `assets/cropper.js`).

## Fields.

field_occupants = People living there
field_address_hint = Permanent / home address
field_name_hint = Full name
field_phone = Phone
field_phone_label_hint = e.g. Self, Wife, WhatsApp
field_phone_number = Phone number
field_phone_note = Label / note
field_phone_note_hint = e.g. Wife, Son, WhatsApp, Work
field_set_primary = Set as primary
field_is_primary = This is their primary number.
field_primary = Primary number
field_dob = Date of birth
field_age = Age
field_age_hint = If the date of birth isn't known
field_opening = Opening balance (बकाया)
field_opening_hint = Old dues owed before tracking (+), or advance credit (−). Leave empty for ₹0.

## Rent and balance texts.

rent_per_month = { $amount }/mo
rent_started = Started at { rent_per_month }
rent_from = From { $month }: { rent_per_month }
rent_remove_change = Remove rent change
billed_from = Billed from { $start }
billed_between = Billed { $start } – { $end }
balance_due = { $amount } due
balance_credit = { $amount } credit

## Upload buttons and the crop dialog.

upload_action = Upload
upload_done = Uploaded
upload_camera = Camera
    .title = Take a photo with camera
cropper_flip = Flip camera
cropper_snap = Capture photo
cropper_camera_hint = Position the subject and tap Capture, then crop and upload.
cropper_retake = Retake
    .title = Take the photo again
cropper_left = Left
    .title = Rotate left
cropper_right = Right
    .title = Rotate right
cropper_aspect = { $aspect ->
    [square] Square
    [card] ID card
    [page] Page
   *[free] Free
}
cropper_whole = Whole image
cropper_crop_hint = Drag the box to move it, the corners to resize. Saved as a compressed WebP image.
cropper_pdf_hint = PDFs are uploaded as they are (4 MB at most).
cropper_resume = Resume camera
cropper_choose_file = Choose file instead
cropper_err_heic = HEIC/HEIF photos aren’t supported by this browser. Use the Camera button, or export/share the photo as JPEG, PNG, or WebP.
cropper_err_tiff = TIFF images aren’t supported by this browser. Convert to JPEG, PNG, or WebP first.
cropper_err_decode = This image couldn’t be opened here. Try a JPEG, PNG, WebP, AVIF, GIF, or BMP image.
cropper_err_convert = This browser couldn’t convert the image. Try another browser.
cropper_err_too_large = The image is too large even after compressing it.
cropper_err_denied = You can’t upload here. Sign in again?
cropper_err_failed = Upload failed, try again.
cropper_err_photo_not_pdf = Pick a photo, not a PDF.
cropper_err_pdf_too_large = This PDF is larger than 4 MB. Compress it first, or upload photos of the pages.
cropper_err_pick_photo = Pick a photo.
cropper_err_pick_photo_or_pdf = Pick a photo or a PDF.
cropper_err_camera_denied = Camera permission was denied. Allow camera access or choose a file instead.
cropper_err_camera_none = No camera available. Choose a file instead.
cropper_err_camera_failed = The camera could not be started ({ $detail }). Choose a file instead.
cropper_err_snap = The photo could not be taken. Try again.
cropper_err_paused = Camera paused while the app was in the background.
