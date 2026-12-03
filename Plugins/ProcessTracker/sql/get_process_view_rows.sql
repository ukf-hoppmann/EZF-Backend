DECLARE @processId UNIQUEIDENTIFIER = @p1;
DECLARE @filterJson NVARCHAR(MAX) = @p2;

/* -------------------------------------------------------------------------
   1. Parse filters exactly once
   ------------------------------------------------------------------------- */
IF OBJECT_ID('tempdb..#fc') IS NOT NULL DROP TABLE #fc;

CREATE TABLE #fc (
    columnLabel NVARCHAR(100) NOT NULL,
    fieldId UNIQUEIDENTIFIER NULL,
    logic NVARCHAR(10) NOT NULL,
    jsonKey NVARCHAR(100) NULL,
    operator NVARCHAR(20) NULL,
    rawValue NVARCHAR(200) NULL,
    valueDate DATE NULL,
    valueNumber FLOAT NULL
);

INSERT INTO #fc (
    columnLabel,
    fieldId,
    logic,
    jsonKey,
    operator,
    rawValue,
    valueDate,
    valueNumber
)
SELECT
    f.columnLabel,
    TRY_CONVERT(UNIQUEIDENTIFIER, NULLIF(f.columnLabel, 'STATIC')) AS fieldId,
    COALESCE(NULLIF(f.logic, ''), 'AND') AS logic,
    c.jsonKey,
    c.operator,
    c.rawValue,
    TRY_CONVERT(DATE, c.rawValue) AS valueDate,
    TRY_CONVERT(FLOAT, c.rawValue) AS valueNumber
FROM OPENJSON(ISNULL(@filterJson, N'[]'))
WITH (
    columnLabel NVARCHAR(100) '$.columnLabel',
    logic       NVARCHAR(10)  '$.logic',
    conditions  NVARCHAR(MAX) '$.conditions' AS JSON
) AS f
CROSS APPLY OPENJSON(f.conditions)
WITH (
    jsonKey  NVARCHAR(100) '$.jsonKey',
    operator NVARCHAR(20)  '$.operator',
    rawValue NVARCHAR(200) '$.value'
) AS c;

CREATE INDEX IX_fc_field
    ON #fc(fieldId)
    INCLUDE (logic, jsonKey, operator, rawValue, valueDate, valueNumber);

-- Match the process-view query: prefer active process_values per patient/process,
-- otherwise use the newest inactive row as the representative.
/* -------------------------------------------------------------------------
   2. Materialize candidate process values once
   ------------------------------------------------------------------------- */
IF OBJECT_ID('tempdb..#candidatePv') IS NOT NULL DROP TABLE #candidatePv;

CREATE TABLE #candidatePv (
    processValueId UNIQUEIDENTIFIER NOT NULL,
    process_id UNIQUEIDENTIFIER NOT NULL,
    patient_id UNIQUEIDENTIFIER NOT NULL,
    created_by UNIQUEIDENTIFIER NULL,
    CONSTRAINT PK_candidatePv PRIMARY KEY CLUSTERED (processValueId)
);

INSERT INTO #candidatePv (processValueId, process_id, patient_id, created_by)
SELECT
    ranked.id,
    ranked.process_id,
    ranked.patient_id,
    ranked.created_by
FROM (
    SELECT
        pv.id,
        pv.process_id,
        pv.patient_id,
        pv.created_by,
        ROW_NUMBER() OVER (
            PARTITION BY pv.patient_id, pv.process_id
            ORDER BY
                CASE WHEN pv.active = 1 THEN 0 ELSE 1 END,
                pv.created_at DESC,
                pv.id DESC
        ) AS selection_rank
    FROM process_values AS pv
    WHERE pv.process_id = @processId
) AS ranked
INNER JOIN users AS creator
    ON creator.id = ranked.created_by
WHERE ranked.selection_rank = 1;

CREATE INDEX IX_candidatePv_patient
    ON #candidatePv(patient_id)
    INCLUDE (process_id);

/* -------------------------------------------------------------------------
   3. Apply STATIC patient filters once per patient
   ------------------------------------------------------------------------- */
IF OBJECT_ID('tempdb..#matchedPv') IS NOT NULL DROP TABLE #matchedPv;

CREATE TABLE #matchedPv (
    processValueId UNIQUEIDENTIFIER NOT NULL,
    process_id UNIQUEIDENTIFIER NOT NULL,
    patient_id UNIQUEIDENTIFIER NOT NULL,
    CONSTRAINT PK_matchedPv PRIMARY KEY CLUSTERED (processValueId)
);

IF NOT EXISTS (SELECT 1 FROM #fc WHERE columnLabel = 'STATIC')
BEGIN
    INSERT INTO #matchedPv (processValueId, process_id, patient_id)
    SELECT processValueId, process_id, patient_id
    FROM #candidatePv;
END
ELSE
BEGIN
    /* A patient can occur in multiple process_values. Evaluate static
       conditions at patient level and join the result back to all candidates. */
    IF OBJECT_ID('tempdb..#staticMatchedPatients') IS NOT NULL DROP TABLE #staticMatchedPatients;

    CREATE TABLE #staticMatchedPatients (
        patient_id UNIQUEIDENTIFIER NOT NULL,
        CONSTRAINT PK_staticMatchedPatients PRIMARY KEY CLUSTERED (patient_id)
    );

    INSERT INTO #staticMatchedPatients (patient_id)
    SELECT
        cpv.patient_id
    FROM (
        SELECT DISTINCT patient_id
        FROM #candidatePv
    ) AS cpv
    INNER JOIN patients AS pat
        ON pat.id = cpv.patient_id
    INNER JOIN #fc AS sc
        ON sc.columnLabel = 'STATIC'
    CROSS APPLY (
        SELECT
            CASE
                WHEN sc.jsonKey = 'first_name' THEN
                    CASE
                        WHEN sc.operator = 'LIKE'        AND pat.first_name LIKE sc.rawValue THEN 1
                        WHEN sc.operator = 'NOT LIKE'    AND pat.first_name NOT LIKE sc.rawValue THEN 1
                        WHEN sc.operator = '='           AND pat.first_name = sc.rawValue THEN 1
                        WHEN sc.operator = '!='          AND pat.first_name <> sc.rawValue THEN 1
                        WHEN sc.operator = 'IS NULL'     AND pat.first_name IS NULL THEN 1
                        WHEN sc.operator = 'IS NOT NULL' AND pat.first_name IS NOT NULL THEN 1
                        ELSE 0
                    END
                WHEN sc.jsonKey = 'last_name' THEN
                    CASE
                        WHEN sc.operator = 'LIKE'        AND pat.last_name LIKE sc.rawValue THEN 1
                        WHEN sc.operator = 'NOT LIKE'    AND pat.last_name NOT LIKE sc.rawValue THEN 1
                        WHEN sc.operator = '='           AND pat.last_name = sc.rawValue THEN 1
                        WHEN sc.operator = '!='          AND pat.last_name <> sc.rawValue THEN 1
                        WHEN sc.operator = 'IS NULL'     AND pat.last_name IS NULL THEN 1
                        WHEN sc.operator = 'IS NOT NULL' AND pat.last_name IS NOT NULL THEN 1
                        ELSE 0
                    END
                WHEN sc.jsonKey = 'sex' THEN
                    CASE
                        WHEN sc.operator = '='           AND pat.sex = sc.rawValue THEN 1
                        WHEN sc.operator = '!='          AND pat.sex <> sc.rawValue THEN 1
                        WHEN sc.operator = 'LIKE'        AND pat.sex LIKE sc.rawValue THEN 1
                        WHEN sc.operator = 'NOT LIKE'    AND pat.sex NOT LIKE sc.rawValue THEN 1
                        WHEN sc.operator = 'IS NULL'     AND pat.sex IS NULL THEN 1
                        WHEN sc.operator = 'IS NOT NULL' AND pat.sex IS NOT NULL THEN 1
                        ELSE 0
                    END
                WHEN sc.jsonKey = 'primary_hospital_id' THEN
                    CASE
                        WHEN sc.operator = '='           AND TRY_CONVERT(FLOAT, pat.primary_hospital_id) = sc.valueNumber THEN 1
                        WHEN sc.operator = '!='          AND TRY_CONVERT(FLOAT, pat.primary_hospital_id) <> sc.valueNumber THEN 1
                        WHEN sc.operator = '>'           AND TRY_CONVERT(FLOAT, pat.primary_hospital_id) > sc.valueNumber THEN 1
                        WHEN sc.operator = '>='          AND TRY_CONVERT(FLOAT, pat.primary_hospital_id) >= sc.valueNumber THEN 1
                        WHEN sc.operator = '<'           AND TRY_CONVERT(FLOAT, pat.primary_hospital_id) < sc.valueNumber THEN 1
                        WHEN sc.operator = '<='          AND TRY_CONVERT(FLOAT, pat.primary_hospital_id) <= sc.valueNumber THEN 1
                        WHEN sc.operator = 'LIKE'        AND pat.primary_hospital_id LIKE sc.rawValue THEN 1
                        WHEN sc.operator = 'NOT LIKE'    AND pat.primary_hospital_id NOT LIKE sc.rawValue THEN 1
                        WHEN sc.operator = 'IS NULL'     AND pat.primary_hospital_id IS NULL THEN 1
                        WHEN sc.operator = 'IS NOT NULL' AND pat.primary_hospital_id IS NOT NULL THEN 1
                        ELSE 0
                    END
                WHEN sc.jsonKey = 'date_of_birth' THEN
                    CASE
                        WHEN sc.valueDate IS NOT NULL THEN
                            CASE
                                WHEN sc.operator = '='  AND CONVERT(DATE, pat.date_of_birth) = sc.valueDate THEN 1
                                WHEN sc.operator = '!=' AND CONVERT(DATE, pat.date_of_birth) <> sc.valueDate THEN 1
                                WHEN sc.operator = '>'  AND CONVERT(DATE, pat.date_of_birth) > sc.valueDate THEN 1
                                WHEN sc.operator = '>=' AND CONVERT(DATE, pat.date_of_birth) >= sc.valueDate THEN 1
                                WHEN sc.operator = '<'  AND CONVERT(DATE, pat.date_of_birth) < sc.valueDate THEN 1
                                WHEN sc.operator = '<=' AND CONVERT(DATE, pat.date_of_birth) <= sc.valueDate THEN 1
                                ELSE 0
                            END
                        WHEN sc.operator = 'IS NULL'     AND pat.date_of_birth IS NULL THEN 1
                        WHEN sc.operator = 'IS NOT NULL' AND pat.date_of_birth IS NOT NULL THEN 1
                        ELSE 0
                    END
                ELSE 0
            END AS conditionMatch
    ) AS matchValue
    GROUP BY cpv.patient_id
    HAVING
        (MAX(sc.logic) = 'AND' AND SUM(matchValue.conditionMatch) = COUNT(*))
        OR
        (MAX(sc.logic) = 'OR' AND SUM(matchValue.conditionMatch) > 0)

    INSERT INTO #matchedPv (processValueId, process_id, patient_id)
    SELECT
        cpv.processValueId,
        cpv.process_id,
        cpv.patient_id
    FROM #candidatePv AS cpv
    INNER JOIN #staticMatchedPatients AS smp
        ON smp.patient_id = cpv.patient_id;
END;

/* -------------------------------------------------------------------------
   4. Nothing dynamic? Then the COUNT is already known.
   ------------------------------------------------------------------------- */
IF NOT EXISTS (
    SELECT 1
    FROM #fc
    WHERE fieldId IS NOT NULL
)
BEGIN
    SELECT COUNT(*) AS total_count
    FROM #matchedPv;
    RETURN;
END;

/* -------------------------------------------------------------------------
   5. Resolve active forms only for still-matching candidates
   ------------------------------------------------------------------------- */
IF OBJECT_ID('tempdb..#activeForms') IS NOT NULL DROP TABLE #activeForms;

CREATE TABLE #activeForms (
    processValueId UNIQUEIDENTIFIER NOT NULL,
    patient_id UNIQUEIDENTIFIER NOT NULL,
    process_id UNIQUEIDENTIFIER NOT NULL,
    form_id UNIQUEIDENTIFIER NOT NULL
);

INSERT INTO #activeForms (processValueId, patient_id, process_id, form_id)
SELECT
    cpv.processValueId,
    cpv.patient_id,
    cpv.process_id,
    pf.form_id
FROM #matchedPv AS cpv
INNER JOIN process_forms AS pf
    ON pf.process_id = cpv.process_id
   AND pf.active = 1;

CREATE INDEX IX_activeForms_pv_form
    ON #activeForms(processValueId, form_id)
    INCLUDE (patient_id, process_id);

/* -------------------------------------------------------------------------
   6. Find exactly one root form value per process/form/patient.

   The original predicate reduces to "form value is not a child".
   The parent-side relation is irrelevant for determining root status:
   no child means root, regardless of whether a parent relation exists.
   ------------------------------------------------------------------------- */
IF OBJECT_ID('tempdb..#rootFormValues') IS NOT NULL DROP TABLE #rootFormValues;

CREATE TABLE #rootFormValues (
    processValueId UNIQUEIDENTIFIER NOT NULL,
    form_id UNIQUEIDENTIFIER NOT NULL,
    patient_id UNIQUEIDENTIFIER NOT NULL,
    form_value_id UNIQUEIDENTIFIER NOT NULL
);

INSERT INTO #rootFormValues (processValueId, form_id, patient_id, form_value_id)
SELECT
    af.processValueId,
    af.form_id,
    af.patient_id,
    root.form_value_id
FROM #activeForms AS af
CROSS APPLY (
    SELECT TOP (1)
        fv.id AS form_value_id
    FROM form_values AS fv
    WHERE fv.process_value_id = af.processValueId
      AND fv.form_id = af.form_id
      AND fv.patient_id = af.patient_id
      AND fv.active = 1
      AND NOT EXISTS (
          SELECT 1
          FROM form_form_values AS relation
          WHERE relation.child_form_value_id = fv.id
      )
    ORDER BY fv.id
) AS root;

CREATE INDEX IX_rootFormValues_pv_form
    ON #rootFormValues(processValueId, form_id)
    INCLUDE (patient_id, form_value_id);

/* -------------------------------------------------------------------------
   7. Evaluate only requested fields against those root form values.

   Enum values are resolved directly instead of using the broad
   ProcessValueViewForEnums view. This restricts the work to the currently
   relevant process values/forms/fields.
   ------------------------------------------------------------------------- */
IF OBJECT_ID('tempdb..#dynamicEval') IS NOT NULL DROP TABLE #dynamicEval;

CREATE TABLE #dynamicEval (
    processValueId UNIQUEIDENTIFIER NOT NULL,
    columnLabel NVARCHAR(100) NOT NULL,
    logic NVARCHAR(10) NOT NULL,
    operator NVARCHAR(20) NULL,
    rawValue NVARCHAR(200) NULL,
    valueDate DATE NULL,
    valueNumber FLOAT NULL,
    field_type NVARCHAR(50) NULL,
    cmpValue NVARCHAR(200) NULL,
    cmpDate DATE NULL,
    cmpNumber FLOAT NULL
);

INSERT INTO #dynamicEval (
    processValueId,
    columnLabel,
    logic,
    operator,
    rawValue,
    valueDate,
    valueNumber,
    field_type,
    cmpValue,
    cmpDate,
    cmpNumber
)
SELECT
    rv.processValueId,
    CONVERT(NVARCHAR(36), flds.id) AS columnLabel,
    fc.logic,
    fc.operator,
    fc.rawValue,
    fc.valueDate,
    fc.valueNumber,
    flds.field_type,
    vals.cmpValue,
    dt.cmpDate,
    TRY_CONVERT(FLOAT, vals.cmpValue)
FROM #rootFormValues AS rv
INNER JOIN form_fields AS ff
    ON ff.form_id = rv.form_id
   AND ff.active = 1
INNER JOIN fields AS flds
    ON flds.id = ff.field_id
   AND flds.active = 1
INNER JOIN #fc AS fc
    ON fc.fieldId = flds.id
LEFT JOIN text_values AS tv
    ON tv.form_value_id = rv.form_value_id
   AND tv.field_id = flds.id
   AND tv.active = 1
LEFT JOIN number_values AS nv
    ON nv.form_value_id = rv.form_value_id
   AND nv.field_id = flds.id
   AND nv.active = 1
LEFT JOIN boolean_values AS bv
    ON bv.form_value_id = rv.form_value_id
   AND bv.field_id = flds.id
   AND bv.active = 1
LEFT JOIN datetime_values AS dtv
    ON dtv.form_value_id = rv.form_value_id
   AND dtv.field_id = flds.id
   AND dtv.active = 1
LEFT JOIN form_form_values AS ffv
    ON ffv.form_value_id = rv.form_value_id
   AND ffv.field_id = flds.id
   AND ffv.active = 1
LEFT JOIN forms AS frms
    ON frms.id = rv.form_id
   AND frms.active = 1
LEFT JOIN enum_values AS ev
    ON frms.id IS NOT NULL
   AND ev.form_value_id = rv.form_value_id
   AND ev.active = 1
LEFT JOIN enum_options AS eo
    ON frms.id IS NOT NULL
   AND eo.id = ev.enum_id
   AND eo.field_id = flds.id
   AND eo.enum_option IS NOT NULL
   AND eo.active = 1
OUTER APPLY (
    SELECT COALESCE(
        tv.value,
        eo.enum_option,
        CONVERT(NVARCHAR(50), ffv.child_form_value_id),
        CONVERT(NVARCHAR(50), nv.value),
        CONVERT(NVARCHAR(50), bv.value),
        CONVERT(NVARCHAR(50), dtv.start, 120)
    ) AS cmpValue
) AS vals
OUTER APPLY (
    SELECT CONVERT(DATE, dtv.start) AS cmpDate
) AS dt;

CREATE INDEX IX_dynamicEval_pv_field
    ON #dynamicEval(processValueId, columnLabel)
    INCLUDE (logic, operator, rawValue, valueDate, valueNumber, field_type, cmpValue, cmpDate, cmpNumber);

/* -------------------------------------------------------------------------
   8. Collapse conditions per requested field and then per process value

   As in the original query, a missing field produces no dynamic row and is
   therefore ignored by the final test. Only labels that actually produce a
   row participate in the AND/OR evaluation.
   ------------------------------------------------------------------------- */
;WITH dynamicConditionMatches AS (
    SELECT
        de.processValueId,
        de.columnLabel,
        de.logic,
        CASE
            WHEN de.field_type = 'date'
                 AND de.cmpDate IS NOT NULL
                 AND de.valueDate IS NOT NULL THEN
                CASE
                    WHEN de.operator = '='  AND de.cmpDate = de.valueDate THEN 1
                    WHEN de.operator = '!=' AND de.cmpDate <> de.valueDate THEN 1
                    WHEN de.operator = '>'  AND de.cmpDate > de.valueDate THEN 1
                    WHEN de.operator = '>=' AND de.cmpDate >= de.valueDate THEN 1
                    WHEN de.operator = '<'  AND de.cmpDate < de.valueDate THEN 1
                    WHEN de.operator = '<=' AND de.cmpDate <= de.valueDate THEN 1
                    ELSE 0
                END
            WHEN de.operator = 'LIKE'     AND de.cmpValue LIKE de.rawValue THEN 1
            WHEN de.operator = 'NOT LIKE' AND de.cmpValue NOT LIKE de.rawValue THEN 1
            WHEN de.operator = '='        AND de.cmpValue = de.rawValue THEN 1
            WHEN de.operator = '!='       AND de.cmpValue <> de.rawValue THEN 1
            WHEN de.valueNumber IS NOT NULL AND de.operator = '>'  AND de.cmpNumber >  de.valueNumber THEN 1
            WHEN de.valueNumber IS NOT NULL AND de.operator = '>=' AND de.cmpNumber >= de.valueNumber THEN 1
            WHEN de.valueNumber IS NOT NULL AND de.operator = '<'  AND de.cmpNumber <  de.valueNumber THEN 1
            WHEN de.valueNumber IS NOT NULL AND de.operator = '<=' AND de.cmpNumber <= de.valueNumber THEN 1
            WHEN de.operator = 'IS NULL'     AND de.cmpValue IS NULL THEN 1
            WHEN de.operator = 'IS NOT NULL' AND de.cmpValue IS NOT NULL THEN 1
            ELSE 0
        END AS conditionMatch
    FROM #dynamicEval AS de
),

dynamicLabelMatches AS (
    SELECT
        processValueId,
        columnLabel,
        CASE
            WHEN MAX(logic) = 'AND' AND SUM(conditionMatch) = COUNT(*) THEN 1
            WHEN MAX(logic) = 'OR'  AND SUM(conditionMatch) > 0 THEN 1
            ELSE 0
        END AS labelMatched
    FROM dynamicConditionMatches
    GROUP BY processValueId, columnLabel
),

dynamicMatchPerPv AS (
    SELECT
        processValueId,
        CASE
            WHEN SUM(labelMatched) = COUNT(*) THEN 1
            ELSE 0
        END AS dynamicMatched
    FROM dynamicLabelMatches
    GROUP BY processValueId
)
SELECT COUNT(*) AS total_count
FROM #matchedPv AS cpv
LEFT JOIN dynamicMatchPerPv AS dm
    ON dm.processValueId = cpv.processValueId
WHERE ISNULL(dm.dynamicMatched, 1) = 1;
