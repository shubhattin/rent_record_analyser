### लेखापरीक्षा पृष्ठ (`views/audit.rs`)। प्रविष्टियाँ स्वयं अंग्रेज़ी में संचित हैं।

audit_intro = भुगतान, कक्ष, किरायेदार, देय और अधिकार का प्रत्येक परिवर्तन। केवल प्रशासकों को दृश्य।
audit_entity = { $entity ->
    [record] प्रविष्टियाँ
    [renter] किरायेदार
    [phone] दूरभाष
    [stay] निवास
    [room] कक्ष
    [rate_change] किराया-परिवर्तन
    [adjustment] समायोजन
    [document] प्रलेख
    [file] संचिकाएँ
    [permission] अधिकार
    [hold] धारित राशि
   *[all] सब
}
audit_shown = { $total } में से { $shown } प्रविष्टियाँ
audit_load_failed = लेखापरीक्षा प्राप्त नहीं हो सकी
audit_empty = कोई प्रविष्टि नहीं
audit_empty_hint = परिवर्तन यहाँ कर्ता के नाम सहित दिखेंगे।
audit_details = विवरण (JSON)
