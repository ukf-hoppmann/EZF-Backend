#[path = "../src/DataAccess/SnvReader.rs"]
mod snv_reader;

use snv_reader::{
    SNV_LOAD_SQL, SnvLoadReadError, normalize_snv_payload, resolve_analysis_selections,
};
use serde_json::json;
use uuid::Uuid;

fn id(value: u128) -> Uuid {
    Uuid::from_u128(value)
}

#[test]
fn analysis_zero_is_selected_for_each_patient_in_request_order() {
    let patient_one = id(1);
    let patient_two = id(2);
    let selections = resolve_analysis_selections(
        &[patient_two, patient_one],
        &[
            (patient_one, vec![id(13), id(11), id(12)]),
            (patient_two, vec![id(22), id(21)]),
        ],
    )
    .unwrap();

    assert_eq!(selections[0].patient_id, patient_two);
    assert_eq!(selections[0].analysis_id, Some(id(21)));
    assert_eq!(selections[1].patient_id, patient_one);
    assert_eq!(selections[1].analysis_id, Some(id(11)));
}

#[test]
fn missing_analysis_is_a_not_loaded_selection_instead_of_a_technical_error() {
    let patient_one = id(1);
    let patient_two = id(2);
    let selections = resolve_analysis_selections(
        &[patient_one, patient_two],
        &[(patient_one, vec![id(11)]), (patient_two, vec![])],
    )
    .unwrap();

    assert_eq!(selections[0].analysis_id, Some(id(11)));
    assert_eq!(selections[1].analysis_id, None);
}

#[test]
fn duplicate_patients_are_rejected_before_database_access() {
    let error =
        resolve_analysis_selections(&[id(1), id(1)], &[(id(1), vec![id(11)])]).unwrap_err();
    assert_eq!(error, SnvLoadReadError::DuplicatePatient(id(1)));
}

#[test]
fn reader_sql_is_parameterized_read_only_and_restricted_to_snv_tables() {
    assert!(SNV_LOAD_SQL.contains("@p1"));
    assert!(SNV_LOAD_SQL.contains("ORDER BY a.id"));
    assert!(SNV_LOAD_SQL.contains("analysis_specific_variants"));
    assert!(SNV_LOAD_SQL.contains("simple_variants"));
    assert!(SNV_LOAD_SQL.contains("annotation_maps"));
    let normalized = SNV_LOAD_SQL.to_ascii_uppercase();
    for product_table in [
        "PATIENTS",
        "SAMPLES",
        "SEQUENCES",
        "ANALYSES",
        "VARIANTS",
        "SIMPLE_VARIANTS",
        "ANALYSIS_SPECIFIC_VARIANTS",
        "ANNOTATIONS",
    ] {
        assert!(!normalized.contains(&format!("INSERT INTO {product_table}")));
        assert!(!normalized.contains(&format!("UPDATE {product_table}")));
        assert!(!normalized.contains(&format!("DELETE FROM {product_table}")));
        assert!(!normalized.contains(&format!("MERGE {product_table}")));
    }
}

#[test]
fn json_rows_are_normalized_to_id_maps_and_fixed_width_hashes() {
    let patient_id = id(1);
    let analysis_id = id(11);
    let simple_variant_id = id(21);
    let sequence_id = id(31);
    let annotation_id = id(41);
    let occurrence_id = id(51);
    let payload = json!({
        "selections": [{
            "patient_id": patient_id,
            "analysis_id": analysis_id
        }],
        "patients": [{"id": patient_id}],
        "samples": [],
        "sequences": [],
        "seq_ana_maps": [{
            "analysis_id": analysis_id,
            "sequence_id": sequence_id
        }],
        "analyses": [{"id": analysis_id}],
        "variants": [],
        "simple_variants": [{
            "id": simple_variant_id,
            "reference_allele_hash": "0102",
            "alt_allele_hash": "A0B0"
        }],
        "analysis_specific_variants": [],
        "annotations": [],
        "annotation_maps": [{
            "annotation_id": annotation_id,
            "analysis_specific_variant_id": occurrence_id
        }]
    });

    let result = normalize_snv_payload(&payload.to_string()).unwrap();
    let raw = result.raw_data.unwrap();

    assert!(raw["patients"].get(patient_id.to_string()).is_some());
    assert!(raw["analyses"].get(analysis_id.to_string()).is_some());
    assert_eq!(
        raw["simple_variants"][simple_variant_id.to_string()]["reference_allele_hash"]
            .as_array()
            .unwrap()
            .len(),
        32
    );
    assert!(raw["seq_ana_maps"]
        .get(format!("{analysis_id}:{sequence_id}"))
        .is_some());
    assert!(raw["annotation_maps"]
        .get(format!("{annotation_id}:{occurrence_id}"))
        .is_some());
}

#[test]
fn a_missing_analysis_stops_payload_publication() {
    let patient_id = id(1);
    let result = normalize_snv_payload(
        &json!({
            "selections": [{
                "patient_id": patient_id,
                "analysis_id": null
            }]
        })
        .to_string(),
    )
    .unwrap();

    assert!(result.raw_data.is_none());
    assert_eq!(result.selections[0].patient_id, patient_id);
}

#[test]
fn malformed_variant_hashes_are_rejected() {
    for invalid_hash in ["0".to_owned(), "GG".to_owned(), "AA".repeat(33)] {
        let error = normalize_snv_payload(
            &json!({
                "simple_variants": [{
                    "id": id(21),
                    "reference_allele_hash": invalid_hash,
                    "alt_allele_hash": "00"
                }]
            })
            .to_string(),
        )
        .unwrap_err();

        assert!(matches!(error, SnvLoadReadError::InvalidPayload(_)));
    }
}
