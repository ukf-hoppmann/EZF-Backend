//! Logical part of schema like relations of primary key and foreign key of the tables
//! Command, that tables are allowed to be the same query
use crate::InternalData::Scheme::{
    anamnese::*,
    begleiterkrankung::*,
    cccf_zpm_einwilligung::*,
    cccf_zpm_empfehlung::*,
    cccf_zpm_empfehlung_merkmale::*,
    cccf_zpm_kosten::*,
    cccf_zpm_tumorkonferenz::*,
    data_catalogue_entry::*,
    data_form::*,
    data_form_entry::*,
    diagnose::*,
    diagnostik::*,
    einwilligung::*,
    erkrankung::*,
    erkrankung_prozedur::*,
    krankenkasse::*,
    molekulargenetik::*,
    organisationunit::*,
    pathologie::*,
    patient::*,
    property_catalogue::*,
    property_catalogue_version::*,
    property_catalogue_version_entry::*,
    prozedur::*,
    stadium::*,
    studie::*,
    studie_intern::*,
    substanz::*,
    systemtherapie::*,
    verlauf::*,
    weitereklassifikation::*,
};

diesel::joinable!(dk_diagnose -> prozedur (id));
diesel::joinable!(dk_cccf_zpm_tumorkonferenz -> prozedur (id));
diesel::joinable!(dk_cccf_zpm_einwilligung_v2 -> prozedur (id));
diesel::joinable!(dk_pathologie -> prozedur (id));
diesel::joinable!(dk_verlauf -> prozedur (id));
diesel::joinable!(dk_einwilligung -> prozedur (id));
diesel::joinable!(dk_cccf_zpm_kosten -> prozedur (id));
diesel::joinable!(dk_systemtherapie -> prozedur (id));
diesel::joinable!(dk_molekulargenetik -> prozedur (id));
diesel::joinable!(dk_cccf_zpm_empfehlung -> prozedur (id));
diesel::joinable!(erkrankung_prozedur -> erkrankung (erkrankung_id));
diesel::joinable!(erkrankung_prozedur -> prozedur (prozedur_id));
diesel::joinable!(dk_substanz -> prozedur (id));
diesel::joinable!(dk_diagnostik -> prozedur (id));
diesel::joinable!(prozedur -> data_form (data_form_id));
diesel::joinable!(data_form_entry -> data_form (data_form_id));
diesel::joinable!(data_form_entry -> data_catalogue_entry (data_catalogue_entry_id));
diesel::joinable!(data_catalogue_entry -> property_catalogue (property_catalogue_version_entry_id));
diesel::joinable!(property_catalogue_version -> property_catalogue (datacatalog_id));
diesel::joinable!(property_catalogue_version_entry -> property_catalogue_version (property_version_id));
diesel::joinable!(prozedur -> organisationunit (dokumentierende_fachabteilung));
diesel::joinable!(dk_anamnese -> prozedur (id));
diesel::joinable!(dk_begleiterkrankung -> prozedur (id));
diesel::joinable!(dk_cccf_zpm_empfehlung -> dk_systemtherapie (therapie));
diesel::joinable!(dk_cccf_zpm_empfehlung_merkmale -> dk_cccf_zpm_empfehlung (eintrag_id));
diesel::joinable!(dk_studie -> prozedur (id));
diesel::joinable!(dk_stadium -> prozedur (id));
diesel::joinable!(dk_weitereklassifikation -> prozedur (id));
diesel::joinable!(studie -> property_catalogue_version_entry (property_version_entry));

diesel::allow_tables_to_appear_in_same_query!(
    dk_diagnose,
    dk_cccf_zpm_tumorkonferenz,
    patient,
    prozedur,
    dk_pathologie,
    dk_verlauf,
    dk_einwilligung,
    dk_cccf_zpm_kosten,
    dk_systemtherapie,
    dk_molekulargenetik,
    dk_cccf_zpm_empfehlung,
    dk_cccf_zpm_einwilligung_v2,
    erkrankung,
    erkrankung_prozedur,
    dk_substanz,
    dk_diagnostik,
    data_form,
    data_form_entry,
    data_catalogue_entry,
    property_catalogue,
    property_catalogue_version,
    property_catalogue_version_entry,
    organisationunit,
    krankenkasse,
    dk_anamnese,
    dk_begleiterkrankung,
    dk_cccf_zpm_empfehlung_merkmale,
    dk_studie,
    dk_stadium,
    dk_weitereklassifikation,
    studie
);
