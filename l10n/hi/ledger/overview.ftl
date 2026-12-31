### मासिक टैब, सारांश-पत्रक और टैबों के ऊपर की पट्टी (`views/overview.rs`)।

## प्रवृत्ति-पत्रक।

tile_occupancy = अधिभोग
tile_all_occupied = सभी भरे
tile_vacant = { $count } रिक्त
tile_agreed_rent = निर्धारित मासिक किराया
tile_no_stays = अभी कोई सक्रिय निवास नहीं
tile_active_renters = { $count } सक्रिय किरायेदार
tile_lifetime_net = समग्र शुद्ध
tile_months_recorded = { $count } मास अंकित
tile_electricity = बिजली (पिछले 12 मास)
tile_no_bills = पिछले 12 मास में कोई देयक नहीं
tile_no_rent = पिछले 12 मास में कोई किराया नहीं
tile_of_rent = किराये का { $pct }

## संग्रह और बकाया पत्रक।

fig_cycle_remaining = इस चक्र में शेष
fig_all_settled = सब चुकता
fig_renters_pending = { $count } किरायेदार शेष
fig_backlog = समग्र बकाया
fig_no_dues = कोई बकाया नहीं
fig_across_renters = { $count } किरायेदारों पर
fig_collected = इस चक्र में प्राप्त
fig_awaiting = { $amount } अनुमोदन लंबित
fig_advance = अग्रिम राशि
fig_paid_ahead = अग्रिम प्रदत्त
fig_held = संग्राहक-धारित
fig_held_from = { $month } का { $amount }
fig_across_collectors = { $count } संग्राहकों के पास
fig_net_owner = स्वामी के पास शुद्ध
fig_of_expected = अपेक्षित { $amount } में से
collection_title = संग्रह और बकाया
collection_view_renters = किरायेदार देखें
collection_progress = { $expected } में से { $collected } प्राप्त ({ $pct }%)
collection_progress_label = { $month } का प्राप्त किराया
collection_empty =
    .before = मासिक संग्रह और बकाया देखने के लिए
    .link = कक्ष
    .after = पृष्ठ पर किरायेदार जोड़ें।

## टैबों के ऊपर की पट्टी।

strip_avg = औसत / मास

## मासिक टैब।

overview_load_failed = प्रविष्टियाँ प्राप्त नहीं हो सकीं
overview_empty = अभी कोई प्रविष्टि नहीं
overview_paid = { $count } प्रदत्त
overview_months_shown = { $total } में से { $shown } मास
