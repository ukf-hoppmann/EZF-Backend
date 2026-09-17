DECLARE @requested TABLE (ordinal int NOT NULL, patient_id uniqueidentifier NOT NULL);
INSERT INTO @requested (ordinal, patient_id)
SELECT CONVERT(int, [key]), TRY_CONVERT(uniqueidentifier, value)
FROM OPENJSON(@p1)
WHERE TRY_CONVERT(uniqueidentifier, value) IS NOT NULL;

DECLARE @selected TABLE (
    ordinal int NOT NULL,
    patient_id uniqueidentifier NOT NULL,
    analysis_id uniqueidentifier NULL
);
INSERT INTO @selected (ordinal, patient_id, analysis_id)
SELECT requested.ordinal, requested.patient_id, (
    SELECT TOP (1) a.id
    FROM samples s
    INNER JOIN sequences seq ON seq.sample_id = s.id
    INNER JOIN seq_ana_maps sam ON sam.sequence_id = seq.id
    INNER JOIN analyses a ON a.id = sam.analysis_id
    WHERE s.patient_id = requested.patient_id
    ORDER BY a.id
)
FROM @requested requested;

SELECT (
SELECT
JSON_QUERY(COALESCE((
    SELECT patient_id, analysis_id FROM @selected ORDER BY ordinal FOR JSON PATH
), '[]')) AS selections,
JSON_QUERY(COALESCE((
    SELECT DISTINCT p.id, p.first_name, p.last_name, p.primary_hospital_id,
        p.date_of_birth, p.sex, p.created_at, p.changed_at, p.created_by
    FROM patients p
    INNER JOIN @selected selected ON selected.patient_id = p.id
    WHERE selected.analysis_id IS NOT NULL
    FOR JSON PATH
), '[]')) AS patients,
JSON_QUERY(COALESCE((
    SELECT DISTINCT s.id, s.patient_id, s.tissue_type, s.tumor_cell_content,
        s.sample_id, s.sample_type, s.created_by, s.changed_at, s.created_at
    FROM samples s
    INNER JOIN sequences seq ON seq.sample_id = s.id
    INNER JOIN seq_ana_maps sam ON sam.sequence_id = seq.id
    INNER JOIN @selected selected
        ON selected.patient_id = s.patient_id AND selected.analysis_id = sam.analysis_id
    FOR JSON PATH
), '[]')) AS samples,
JSON_QUERY(COALESCE((
    SELECT DISTINCT seq.id, seq.sample_id, seq.file_id, seq.sequence_name,
        JSON_QUERY(CASE WHEN ISJSON(seq.sequence_metadata) = 1
            THEN seq.sequence_metadata ELSE '{}' END) AS sequence_metadata,
        seq.created_at, seq.changed_at, seq.created_by
    FROM sequences seq
    INNER JOIN samples s ON s.id = seq.sample_id
    INNER JOIN seq_ana_maps sam ON sam.sequence_id = seq.id
    INNER JOIN @selected selected
        ON selected.patient_id = s.patient_id AND selected.analysis_id = sam.analysis_id
    FOR JSON PATH
), '[]')) AS sequences,
JSON_QUERY(COALESCE((
    SELECT DISTINCT sam.analysis_id, sam.sequence_id
    FROM seq_ana_maps sam
    INNER JOIN sequences seq ON seq.id = sam.sequence_id
    INNER JOIN samples s ON s.id = seq.sample_id
    INNER JOIN @selected selected
        ON selected.patient_id = s.patient_id AND selected.analysis_id = sam.analysis_id
    FOR JSON PATH
), '[]')) AS seq_ana_maps,
JSON_QUERY(COALESCE((
    SELECT DISTINCT a.id, a.reference_genome_id, a.pipeline_id, a.file_id,
        a.date_of_report, a.start_of_analysis,
        JSON_QUERY(CASE WHEN ISJSON(a.qc) = 1 THEN a.qc ELSE '{}' END) AS qc,
        a.changed_at, a.created_at, a.created_by
    FROM analyses a
    INNER JOIN @selected selected ON selected.analysis_id = a.id
    FOR JSON PATH
), '[]')) AS analyses,
JSON_QUERY(COALESCE((
    SELECT DISTINCT v.id, v.changed_at, v.created_at, v.created_by
    FROM variants v
    INNER JOIN simple_variants sv ON sv.variant_id = v.id
    INNER JOIN analysis_specific_variants asv ON asv.variant_id = v.id
    INNER JOIN @selected selected ON selected.analysis_id = asv.analysis_id
    FOR JSON PATH
), '[]')) AS variants,
JSON_QUERY(COALESCE((
    SELECT DISTINCT sv.id, sv.variant_id, sv.reference_allele, sv.alt_allele,
        sv.variant_type,
        CONVERT(varchar(64), sv.reference_allele_hash, 2) AS reference_allele_hash,
        CONVERT(varchar(64), sv.alt_allele_hash, 2) AS alt_allele_hash,
        sv.chromosome, sv.start_position, sv.end_position, sv.created_at, sv.changed_at
    FROM simple_variants sv
    INNER JOIN analysis_specific_variants asv ON asv.variant_id = sv.variant_id
    INNER JOIN @selected selected ON selected.analysis_id = asv.analysis_id
    FOR JSON PATH
), '[]')) AS simple_variants,
JSON_QUERY(COALESCE((
    SELECT DISTINCT asv.id, asv.variant_id, asv.tool_id, asv.analysis_id,
        asv.changed_at, asv.created_at, asv.created_by
    FROM analysis_specific_variants asv
    INNER JOIN simple_variants sv ON sv.variant_id = asv.variant_id
    INNER JOIN @selected selected ON selected.analysis_id = asv.analysis_id
    FOR JSON PATH
), '[]')) AS analysis_specific_variants,
JSON_QUERY(COALESCE((
    SELECT DISTINCT ann.id, ann.annotation_name, ann.annotation_value,
        ann.changed_at, ann.created_at, ann.created_by
    FROM annotations ann
    INNER JOIN annotation_maps am ON am.annotation_id = ann.id
    INNER JOIN analysis_specific_variants asv ON asv.id = am.analysis_specific_variant_id
    INNER JOIN simple_variants sv ON sv.variant_id = asv.variant_id
    INNER JOIN @selected selected ON selected.analysis_id = asv.analysis_id
    FOR JSON PATH
), '[]')) AS annotations,
JSON_QUERY(COALESCE((
    SELECT DISTINCT am.annotation_id, am.analysis_specific_variant_id
    FROM annotation_maps am
    INNER JOIN analysis_specific_variants asv ON asv.id = am.analysis_specific_variant_id
    INNER JOIN simple_variants sv ON sv.variant_id = asv.variant_id
    INNER JOIN @selected selected ON selected.analysis_id = asv.analysis_id
    FOR JSON PATH
), '[]')) AS annotation_maps
FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
) AS payload;
