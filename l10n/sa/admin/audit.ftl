### लेखापरीक्षापृष्ठम् (`views/audit.rs`)। प्रविष्टयः स्वयम् आङ्ग्लभाषायां सञ्चिताः।

audit_intro = प्रदानम्, कक्षाः, अधिवासिनः, देयम्, अधिकारश्च — एतेषां प्रत्येकं परिवर्तनम्। केवलं प्रशासकेभ्यो दृश्यम्।
audit_entity = { $entity ->
    [record] प्रविष्टयः
    [renter] अधिवासिनः
    [phone] दूरभाषाः
    [stay] निवासाः
    [room] कक्षाः
    [rate_change] भाटकपरिवर्तनानि
    [adjustment] समायोजनानि
    [document] प्रलेखाः
    [file] सञ्चिकाः
    [permission] अधिकाराः
    [hold] धारितधनम्
   *[all] सर्वम्
}
audit_shown = { $total } मध्ये { $shown } प्रविष्टयः
audit_load_failed = लेखापरीक्षा न प्राप्ता
audit_empty = कापि प्रविष्टिर्नास्ति
audit_empty_hint = परिवर्तनानि कर्तृनामसहितानि अत्र दृश्यन्ते।
audit_details = विवरणम् (JSON)
