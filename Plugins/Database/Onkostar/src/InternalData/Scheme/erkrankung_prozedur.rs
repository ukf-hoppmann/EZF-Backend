diesel::table! {
    erkrankung_prozedur (erkrankung_id, prozedur_id) {
        erkrankung_id -> Integer,
        prozedur_id -> Integer,
    }
}
