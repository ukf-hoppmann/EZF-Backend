/*
Load after 01_single_patient_single_analysis.json.

Adds cases that the current upload schema cannot express:
- an existing patient without an analysis;
- an unknown dynamic annotation;
- two values for one annotation name on the same variant occurrence.

The script is idempotent for an unchanged test database.
*/

SET NOCOUNT ON;
SET XACT_ABORT ON;

BEGIN TRY
    BEGIN TRANSACTION;

    DECLARE @created_by uniqueidentifier = (
        SELECT TOP (1) created_by
        FROM patients
        WHERE primary_hospital_id = '12345678'
    );

    IF @created_by IS NULL
        THROW 50001, 'Load 01_single_patient_single_analysis.json before 05_edge_cases.sql.', 1;

    DECLARE @patient_without_analysis uniqueidentifier = (
        SELECT id
        FROM patients
        WHERE primary_hospital_id = '00000000'
    );

    IF @patient_without_analysis IS NULL
    BEGIN
        SET @patient_without_analysis = NEWID();

        INSERT INTO patients (
            id,
            first_name,
            last_name,
            primary_hospital_id,
            date_of_birth,
            sex,
            created_by
        )
        VALUES (
            @patient_without_analysis,
            'Nora',
            'NoAnalysis',
            '00000000',
            '1970-01-01',
            'u',
            @created_by
        );
    END;

    IF NOT EXISTS (
        SELECT 1
        FROM patient_identifiers
        WHERE type = 'master'
          AND value = 'TEST-NO-ANALYSIS'
    )
    BEGIN
        INSERT INTO patient_identifiers (
            patient_id,
            type,
            value,
            created_by
        )
        VALUES (
            @patient_without_analysis,
            'master',
            'TEST-NO-ANALYSIS',
            @created_by
        );
    END;

    DECLARE @occurrence_id uniqueidentifier = (
        SELECT TOP (1) asv.id
        FROM patients p
        INNER JOIN samples s
            ON s.patient_id = p.id
        INNER JOIN sequences seq
            ON seq.sample_id = s.id
        INNER JOIN seq_ana_maps sam
            ON sam.sequence_id = seq.id
        INNER JOIN analysis_specific_variants asv
            ON asv.analysis_id = sam.analysis_id
        INNER JOIN simple_variants sv
            ON sv.variant_id = asv.variant_id
        WHERE p.primary_hospital_id = '12345678'
          AND sv.variant_type = 'germline'
          AND sv.chromosome = '1'
          AND sv.start_position = 100001
          AND sv.end_position = 100001
          AND sv.reference_allele = 'A'
          AND sv.alt_allele = 'G'
        ORDER BY asv.created_at, asv.id
    );

    IF @occurrence_id IS NULL
        THROW 50002, 'The baseline SNV occurrence was not found.', 1;

    DECLARE @annotation_id uniqueidentifier;

    SELECT @annotation_id = id
    FROM annotations
    WHERE annotation_name = 'dynamic_test_score'
      AND annotation_value = '7.5';

    IF @annotation_id IS NULL
    BEGIN
        SET @annotation_id = NEWID();

        INSERT INTO annotations (
            id,
            annotation_name,
            annotation_value,
            created_by
        )
        VALUES (
            @annotation_id,
            'dynamic_test_score',
            '7.5',
            @created_by
        );
    END;

    IF NOT EXISTS (
        SELECT 1
        FROM annotation_maps
        WHERE annotation_id = @annotation_id
          AND analysis_specific_variant_id = @occurrence_id
    )
    BEGIN
        INSERT INTO annotation_maps (
            annotation_id,
            analysis_specific_variant_id
        )
        VALUES (
            @annotation_id,
            @occurrence_id
        );
    END;

    INSERT INTO annotations (
        id,
        annotation_name,
        annotation_value,
        created_by
    )
    SELECT
        NEWID(),
        'multi_value_test',
        requested.annotation_value,
        @created_by
    FROM (
        VALUES
            (CAST('alpha' AS varchar(1024))),
            (CAST('beta' AS varchar(1024)))
    ) requested(annotation_value)
    WHERE NOT EXISTS (
        SELECT 1
        FROM annotations existing
        WHERE existing.annotation_name = 'multi_value_test'
          AND existing.annotation_value = requested.annotation_value
    );

    INSERT INTO annotation_maps (
        annotation_id,
        analysis_specific_variant_id
    )
    SELECT
        annotation.id,
        @occurrence_id
    FROM annotations annotation
    WHERE annotation.annotation_name = 'multi_value_test'
      AND annotation.annotation_value IN ('alpha', 'beta')
      AND NOT EXISTS (
          SELECT 1
          FROM annotation_maps existing
          WHERE existing.annotation_id = annotation.id
            AND existing.analysis_specific_variant_id = @occurrence_id
      );

    COMMIT TRANSACTION;
END TRY
BEGIN CATCH
    IF @@TRANCOUNT > 0
        ROLLBACK TRANSACTION;

    THROW;
END CATCH;
