diesel::table! {
    dk_substanz (id) {
        id -> Integer,
        substanz -> Nullable<Varchar>,
        substanz_propcat_version -> Nullable<Integer>,
        /* oralepackungseinheiten -> Nullable<Integer>,
        oralegabe -> Nullable<Varchar>,
        oralegabe_propcat_version -> Nullable<Integer>,
        dosisreduktion -> Nullable<Varchar>,
        dosisreduktion_propcat_version -> Nullable<Integer>, */
    }
}
