use VariantFilter::Domain::{
    AnalysisRecord, AnalysisSpecificVariantRecord, AnnotationKind, AnnotationMapKey,
    AnnotationMapRecord, AnnotationRecord, Chromosome, PatientRecord, PatientSex, SampleRecord,
    SeqAnaMapKey, SeqAnaMapRecord, SequenceRecord, SimpleVariantRecord, SnvDataset, SnvRawData,
    TypedAnnotationValue, VariantRecord, VariantType, Zygosity, annotation_kind,
    interpret_annotation,
};
use chrono::{NaiveDate, NaiveDateTime};
use serde_json::json;
use uuid::Uuid;

fn id(value: u128) -> Uuid {
    Uuid::from_u128(value)
}

fn timestamp() -> NaiveDateTime {
    NaiveDateTime::parse_from_str("2026-07-28 12:00:00", "%Y-%m-%d %H:%M:%S").unwrap()
}

fn fixture() -> (SnvRawData, Uuid, Uuid, Uuid) {
    let patient_one_id = id(1);
    let patient_two_id = id(2);
    let sample_one_id = id(11);
    let sample_two_id = id(12);
    let sequence_one_id = id(21);
    let sequence_two_id = id(22);
    let analysis_id = id(31);
    let variant_id = id(41);
    let simple_variant_id = id(42);
    let occurrence_one_id = id(51);
    let occurrence_two_id = id(52);
    let annotation_one_id = id(61);
    let annotation_two_id = id(62);
    let now = timestamp();

    let patient = |patient_id, hospital_id: &str| PatientRecord {
        id: patient_id,
        first_name: "Test".into(),
        last_name: "Patient".into(),
        primary_hospital_id: hospital_id.into(),
        date_of_birth: NaiveDate::from_ymd_opt(1980, 1, 1).unwrap(),
        sex: PatientSex::Undefined,
        created_at: now,
        changed_at: now,
        created_by: id(900),
    };
    let sample = |sample_id, patient_id| SampleRecord {
        id: sample_id,
        patient_id,
        tissue_type: "tumor".into(),
        tumor_cell_content: 0.5,
        sample_id: format!("sample-{sample_id}"),
        sample_type: "DNA".into(),
        created_by: id(900),
        changed_at: now,
        created_at: now,
    };
    let sequence = |sequence_id, sample_id| SequenceRecord {
        id: sequence_id,
        sample_id,
        file_id: id(sequence_id.as_u128() + 100),
        sequence_name: format!("sequence-{sequence_id}"),
        sequence_metadata: json!({"read_length": 150}),
        created_at: now,
        changed_at: now,
        created_by: id(900),
    };

    let mut raw = SnvRawData::default();
    raw.patients
        .insert(patient_one_id, patient(patient_one_id, "P-1"));
    raw.patients
        .insert(patient_two_id, patient(patient_two_id, "P-2"));
    raw.samples
        .insert(sample_one_id, sample(sample_one_id, patient_one_id));
    raw.samples
        .insert(sample_two_id, sample(sample_two_id, patient_two_id));
    raw.sequences
        .insert(sequence_one_id, sequence(sequence_one_id, sample_one_id));
    raw.sequences
        .insert(sequence_two_id, sequence(sequence_two_id, sample_two_id));
    for sequence_id in [sequence_one_id, sequence_two_id] {
        let key = SeqAnaMapKey {
            analysis_id,
            sequence_id,
        };
        raw.seq_ana_maps.insert(
            key,
            SeqAnaMapRecord {
                analysis_id,
                sequence_id,
            },
        );
    }
    raw.analyses.insert(
        analysis_id,
        AnalysisRecord {
            id: analysis_id,
            reference_genome_id: id(71),
            pipeline_id: id(72),
            file_id: id(73),
            date_of_report: now,
            start_of_analysis: now,
            qc: json!({"passed": true}),
            changed_at: now,
            created_at: now,
            created_by: id(900),
        },
    );
    raw.variants.insert(
        variant_id,
        VariantRecord {
            id: variant_id,
            changed_at: now,
            created_at: now,
            created_by: id(900),
        },
    );
    raw.simple_variants.insert(
        simple_variant_id,
        SimpleVariantRecord {
            id: simple_variant_id,
            variant_id,
            reference_allele: "A".into(),
            alt_allele: "T".into(),
            variant_type: VariantType::Somatic,
            reference_allele_hash: [1; 32],
            alt_allele_hash: [2; 32],
            chromosome: Chromosome::Seven,
            start_position: 140_453_136,
            end_position: 140_453_136,
            created_at: now,
            changed_at: now,
        },
    );
    for (occurrence_id, tool_id) in [(occurrence_one_id, id(81)), (occurrence_two_id, id(82))] {
        raw.analysis_specific_variants.insert(
            occurrence_id,
            AnalysisSpecificVariantRecord {
                id: occurrence_id,
                variant_id,
                tool_id,
                analysis_id,
                changed_at: now,
                created_at: now,
                created_by: id(900),
            },
        );
    }
    for (annotation_id, name, value) in [
        (annotation_one_id, "t_alt_count", "17"),
        (annotation_two_id, "custom_field", "unchanged,raw,value"),
    ] {
        raw.annotations.insert(
            annotation_id,
            AnnotationRecord {
                id: annotation_id,
                annotation_name: name.into(),
                annotation_value: value.into(),
                changed_at: now,
                created_at: now,
                created_by: id(900),
            },
        );
        let key = AnnotationMapKey {
            annotation_id,
            analysis_specific_variant_id: occurrence_one_id,
        };
        raw.annotation_maps.insert(
            key,
            AnnotationMapRecord {
                annotation_id,
                analysis_specific_variant_id: occurrence_one_id,
            },
        );
    }

    (raw, variant_id, occurrence_one_id, occurrence_two_id)
}

#[test]
fn known_and_unknown_annotations_keep_the_exact_raw_value() {
    assert_eq!(annotation_kind("zygosity"), AnnotationKind::Zygosity);
    assert_eq!(annotation_kind("t_ref_count"), AnnotationKind::Integer);
    assert_eq!(annotation_kind("is_hotspot"), AnnotationKind::Boolean);
    assert_eq!(annotation_kind("MOI"), AnnotationKind::String);

    let zygosity = interpret_annotation(id(1), "zygosity", "het");
    assert_eq!(
        zygosity.interpreted_value,
        Some(TypedAnnotationValue::Zygosity(Zygosity::Het))
    );

    let invalid_count = interpret_annotation(id(2), "t_alt_count", "not-an-integer");
    assert_eq!(invalid_count.raw_value, "not-an-integer");
    assert_eq!(invalid_count.interpreted_value, None);

    for (raw_value, expected) in [
        ("hom", Zygosity::Hom),
        ("LOH", Zygosity::Loh),
        (" unk ", Zygosity::Unk),
    ] {
        assert_eq!(
            interpret_annotation(id(4), "zygosity", raw_value).interpreted_value,
            Some(TypedAnnotationValue::Zygosity(expected))
        );
    }
    assert_eq!(
        interpret_annotation(id(5), "is_flag", "true").interpreted_value,
        Some(TypedAnnotationValue::Boolean(true))
    );
    assert_eq!(
        interpret_annotation(id(6), "is_flag", "0").interpreted_value,
        Some(TypedAnnotationValue::Boolean(false))
    );
    assert_eq!(
        interpret_annotation(id(7), "is_flag", "not-a-boolean").interpreted_value,
        None
    );

    let custom = interpret_annotation(id(3), "custom_field", " A,B ");
    assert_eq!(custom.raw_value, " A,B ");
    assert_eq!(
        custom.interpreted_value,
        Some(TypedAnnotationValue::String(" A,B ".into()))
    );
}

#[test]
fn dataset_maps_each_occurrence_to_all_patients_without_record_copies() {
    let (raw, variant_id, occurrence_one_id, occurrence_two_id) = fixture();
    let dataset = SnvDataset::try_from_raw_data(raw).unwrap();

    let patients = dataset.variant_map.by_variant.get(&variant_id).unwrap();
    assert_eq!(patients.len(), 2);
    for occurrences in patients.values() {
        assert_eq!(occurrences, &vec![occurrence_one_id, occurrence_two_id]);
        for occurrence_id in occurrences {
            assert!(
                dataset
                    .raw_data
                    .analysis_specific_variants
                    .contains_key(occurrence_id)
            );
        }
    }
}

#[test]
fn dataset_preserves_multiple_analyses_and_callers_per_variant() {
    let (mut raw, variant_id, occurrence_one_id, occurrence_two_id) = fixture();
    let second_analysis_id = id(32);
    let mut second_analysis = raw.analyses[&id(31)].clone();
    second_analysis.id = second_analysis_id;
    raw.analyses.insert(second_analysis_id, second_analysis);

    let key = SeqAnaMapKey {
        analysis_id: second_analysis_id,
        sequence_id: id(21),
    };
    raw.seq_ana_maps.insert(
        key,
        SeqAnaMapRecord {
            analysis_id: key.analysis_id,
            sequence_id: key.sequence_id,
        },
    );
    raw.analysis_specific_variants
        .get_mut(&occurrence_two_id)
        .unwrap()
        .analysis_id = second_analysis_id;

    let dataset = SnvDataset::try_from_raw_data(raw).unwrap();
    let patients = &dataset.variant_map.by_variant[&variant_id];
    assert_eq!(patients[&id(1)], vec![occurrence_one_id, occurrence_two_id]);
    assert_eq!(patients[&id(2)], vec![occurrence_one_id]);
    assert_eq!(
        dataset.raw_data.analysis_specific_variants[&occurrence_one_id].tool_id,
        id(81)
    );
    assert_eq!(
        dataset.raw_data.analysis_specific_variants[&occurrence_two_id].tool_id,
        id(82)
    );
}

#[test]
fn annotations_are_grouped_by_name_and_allow_multiple_values() {
    let (mut raw, _, occurrence_id, _) = fixture();
    let extra_annotation_id = id(63);
    let now = timestamp();
    raw.annotations.insert(
        extra_annotation_id,
        AnnotationRecord {
            id: extra_annotation_id,
            annotation_name: "t_alt_count".into(),
            annotation_value: "19".into(),
            changed_at: now,
            created_at: now,
            created_by: id(900),
        },
    );
    let key = AnnotationMapKey {
        annotation_id: extra_annotation_id,
        analysis_specific_variant_id: occurrence_id,
    };
    raw.annotation_maps.insert(
        key,
        AnnotationMapRecord {
            annotation_id: extra_annotation_id,
            analysis_specific_variant_id: occurrence_id,
        },
    );

    let annotations = raw.annotations_for_occurrence(occurrence_id).unwrap();
    assert_eq!(annotations["t_alt_count"].len(), 2);
    assert_eq!(
        annotations["custom_field"][0].raw_value,
        "unchanged,raw,value"
    );
}

#[test]
fn orphaned_relationships_are_rejected() {
    let (mut raw, _, _, _) = fixture();
    let sample = raw.samples.values_mut().next().unwrap();
    sample.patient_id = id(999);

    let error = SnvDataset::try_from_raw_data(raw).unwrap_err();
    assert!(error.to_string().contains("samples.patient_id"));
}

#[test]
fn validation_rejects_mismatched_primary_and_composite_keys() {
    let (mut raw, _, _, _) = fixture();
    let patient = raw.patients.remove(&id(1)).unwrap();
    raw.patients.insert(id(999), patient);
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("patients map key")
    );

    let (mut raw, _, _, _) = fixture();
    let key = SeqAnaMapKey {
        analysis_id: id(31),
        sequence_id: id(21),
    };
    let mapping = raw.seq_ana_maps.remove(&key).unwrap();
    raw.seq_ana_maps.insert(
        SeqAnaMapKey {
            analysis_id: id(31),
            sequence_id: id(999),
        },
        mapping,
    );
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("seq_ana_maps map key")
    );

    let (mut raw, _, occurrence_id, _) = fixture();
    let key = AnnotationMapKey {
        annotation_id: id(61),
        analysis_specific_variant_id: occurrence_id,
    };
    let mapping = raw.annotation_maps.remove(&key).unwrap();
    raw.annotation_maps.insert(
        AnnotationMapKey {
            annotation_id: id(61),
            analysis_specific_variant_id: id(52),
        },
        mapping,
    );
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("annotation_maps map key")
    );
}

#[test]
fn validation_rejects_all_required_missing_references() {
    let (mut raw, _, _, _) = fixture();
    raw.sequences.get_mut(&id(21)).unwrap().sample_id = id(999);
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("sequences.sample_id")
    );

    let (mut raw, _, _, _) = fixture();
    let key = SeqAnaMapKey {
        analysis_id: id(31),
        sequence_id: id(21),
    };
    raw.seq_ana_maps.remove(&key);
    let key = SeqAnaMapKey {
        analysis_id: id(999),
        sequence_id: id(21),
    };
    raw.seq_ana_maps.insert(
        key,
        SeqAnaMapRecord {
            analysis_id: key.analysis_id,
            sequence_id: key.sequence_id,
        },
    );
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("seq_ana_maps.analysis_id")
    );

    let (mut raw, _, _, _) = fixture();
    let key = SeqAnaMapKey {
        analysis_id: id(31),
        sequence_id: id(21),
    };
    raw.seq_ana_maps.remove(&key);
    let key = SeqAnaMapKey {
        analysis_id: id(31),
        sequence_id: id(999),
    };
    raw.seq_ana_maps.insert(
        key,
        SeqAnaMapRecord {
            analysis_id: key.analysis_id,
            sequence_id: key.sequence_id,
        },
    );
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("seq_ana_maps.sequence_id")
    );

    let (mut raw, _, _, _) = fixture();
    raw.simple_variants.get_mut(&id(42)).unwrap().variant_id = id(999);
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("simple_variants.variant_id")
    );

    let (mut raw, _, occurrence_id, _) = fixture();
    raw.analysis_specific_variants
        .get_mut(&occurrence_id)
        .unwrap()
        .variant_id = id(999);
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("analysis_specific_variants.variant_id")
    );

    let (mut raw, _, occurrence_id, _) = fixture();
    raw.analysis_specific_variants
        .get_mut(&occurrence_id)
        .unwrap()
        .analysis_id = id(999);
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("analysis_specific_variants.analysis_id")
    );

    let (mut raw, _, _, _) = fixture();
    raw.annotations.remove(&id(61));
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("annotation_maps.annotation_id")
    );

    let (mut raw, _, occurrence_id, _) = fixture();
    raw.analysis_specific_variants.remove(&occurrence_id);
    assert!(
        raw.validate()
            .unwrap_err()
            .to_string()
            .contains("annotation_maps.analysis_specific_variant_id")
    );
}

#[test]
fn invalid_snv_shape_and_unresolved_analysis_are_rejected() {
    let (mut raw, _, _, _) = fixture();
    raw.simple_variants.clear();
    let error = SnvDataset::try_from_raw_data(raw).unwrap_err();
    assert!(error.to_string().contains("exactly one"));
    assert!(error.to_string().contains("found 0"));

    let (mut raw, variant_id, _, _) = fixture();
    let mut duplicate = raw.simple_variants[&id(42)].clone();
    duplicate.id = id(43);
    raw.simple_variants.insert(duplicate.id, duplicate);
    let error = SnvDataset::try_from_raw_data(raw).unwrap_err();
    assert!(error.to_string().contains(&variant_id.to_string()));
    assert!(error.to_string().contains("found 2"));

    let (mut raw, _, _, _) = fixture();
    raw.seq_ana_maps.clear();
    let error = SnvDataset::try_from_raw_data(raw).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("cannot be resolved to a patient")
    );

    let (raw, _, _, _) = fixture();
    let error = raw.annotations_for_occurrence(id(999)).unwrap_err();
    assert!(error.to_string().contains("analysis_specific_variants.id"));
    assert!(error.to_string().contains(&id(999).to_string()));
}

#[test]
fn serialized_roundtrip_preserves_records_composite_keys_and_footprint() {
    let (raw, _, _, _) = fixture();
    let dataset = SnvDataset::try_from_raw_data(raw).unwrap();

    let encoded = serde_json::to_string(&dataset).unwrap();
    let decoded: SnvDataset = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded, dataset);
    assert_eq!(
        decoded.variant_map,
        SnvDataset::try_from_raw_data(decoded.raw_data.clone())
            .unwrap()
            .variant_map
    );

    let footprint = dataset.serialized_footprint().unwrap();
    assert!(footprint.raw_data_bytes > footprint.variant_map_bytes);
    assert!(footprint.combined_bytes >= footprint.raw_data_bytes);
}
