diesel::table! {
    krankenkasse (id) {
        id -> Integer,
        krankenkassennr -> Varchar,
        bezeichnung -> Nullable<Varchar>,
      /*  strasse -> Nullable<Varchar>,
        plz -> Nullable<Varchar>,
        ort -> Nullable<Varchar>, */
    }
}
