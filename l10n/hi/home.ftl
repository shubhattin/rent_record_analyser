### लेखा-पृष्ठ (`views/home.rs`): टैब और उनके पास की कड़ियाँ।

home_tab = { $tab ->
    [monthly] मासिक
    [records] प्रविष्टियाँ
   *[trends] प्रवृत्तियाँ
}
home_links = कक्ष और किरायेदार
home_link = { $link ->
    [plan] कक्ष
   *[renters] { common_renters }
}
