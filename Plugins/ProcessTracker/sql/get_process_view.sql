SET NOCOUNT ON;

DECLARE @processId UNIQUEIDENTIFIER = @p1;
DECLARE @filterJson NVARCHAR(MAX) = @p2;
DECLARE @sortColumn NVARCHAR(100) = @p3;
DECLARE @dynamicSort BIT = @p4;
DECLARE @sortDescending BIT = @p5;
DECLARE @offsetRows BIGINT = @p6;
DECLARE @fetchRows BIGINT = @p7;

DECLARE @sortColumnLower NVARCHAR(100) = LOWER(@sortColumn);
DECLARE @sortFieldId UNIQUEIDENTIFIER = TRY_CONVERT(UNIQUEIDENTIFIER, @sortColumn);

IF OBJECT_ID('tempdb..#fc') IS NOT NULL DROP TABLE #fc;
IF OBJECT_ID('tempdb..#candidatePv') IS NOT NULL DROP TABLE #candidatePv;
IF OBJECT_ID('tempdb..#activeForms') IS NOT NULL DROP TABLE #activeForms;
IF OBJECT_ID('tempdb..#rootFormValues') IS NOT NULL DROP TABLE #rootFormValues;
IF OBJECT_ID('tempdb..#matchedPv') IS NOT NULL DROP TABLE #matchedPv;
IF OBJECT_ID('tempdb..#enumValues') IS NOT NULL DROP TABLE #enumValues;
IF OBJECT_ID('tempdb..#viewRows') IS NOT NULL DROP TABLE #viewRows;
IF OBJECT_ID('tempdb..#rankedPatients') IS NOT NULL DROP TABLE #rankedPatients;

/* --------------------------------------------------------------------------
   1. Parse filter JSON once
   -------------------------------------------------------------------------- */
CREATE TABLE #fc (
    conditionId INT IDENTITY(1,1) NOT NULL,
    columnLabel NVARCHAR(100) NOT NULL,
    fieldId UNIQUEIDENTIFIER NULL,
    logic NVARCHAR(10) NOT NULL,
    jsonKey NVARCHAR(100) NULL,
    operator NVARCHAR(20) NULL,
    rawValue NVARCHAR(200) NULL,
    valueDate DATE NULL,
    valueNumber FLOAT NULL,
    CONSTRAINT PK_fc PRIMARY KEY CLUSTERED (conditionId)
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
    ISNULL(f.logic, 'AND') AS logic,
    c.jsonKey,
    c.operator,
    c.rawValue,
    TRY_CONVERT(DATE, c.rawValue) AS valueDate,
    TRY_CONVERT(FLOAT, c.rawValue) AS valueNumber
FROM OPENJSON(ISNULL(@filterJson, N'[]'))
WITH (
    columnLabel NVARCHAR(100) '$.columnLabel',
    logic NVARCHAR(10) '$.logic',
    conditions NVARCHAR(MAX) '$.conditions' AS JSON
) f
CROSS APPLY OPENJSON(f.conditions)
WITH (
    jsonKey NVARCHAR(100) '$.jsonKey',
    operator NVARCHAR(20) '$.operator',
    rawValue NVARCHAR(200) '$.value'
) c;

CREATE INDEX IX_fc_columnLabel
    ON #fc(columnLabel)
    INCLUDE (logic, jsonKey, operator, rawValue, valueDate, valueNumber, fieldId);

CREATE INDEX IX_fc_fieldId
    ON #fc(fieldId)
    INCLUDE (logic, jsonKey, operator, rawValue, valueDate, valueNumber, columnLabel)
    WHERE fieldId IS NOT NULL;

-- Prefer an active process_value per patient/process; fall back to the newest
-- inactive row only when no active version exists.
/* --------------------------------------------------------------------------
   2. Candidate process values
      users.created_by validation is redundant because process_values.created_by
      has a FK to users.id in the schema.
   -------------------------------------------------------------------------- */
SELECT
    ranked.id AS processValueId,
    ranked.process_id,
    ranked.patient_id,
    ranked.created_by
INTO #candidatePv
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
WHERE ranked.selection_rank = 1;

CREATE UNIQUE CLUSTERED INDEX CX_candidatePv
    ON #candidatePv(processValueId);

CREATE INDEX IX_candidatePv_patient
    ON #candidatePv(patient_id)
    INCLUDE (process_id, created_by);

/* --------------------------------------------------------------------------
   3. Static conditions first
   -------------------------------------------------------------------------- */
;WITH staticConditions AS (
    SELECT
        columnLabel,
        logic,
        jsonKey,
        operator,
        rawValue,
        valueNumber,
        valueDate
    FROM #fc
    WHERE columnLabel = 'STATIC'
),
staticEval AS (
    SELECT
        cpv.processValueId,
        sc.logic,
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
                    WHEN sc.operator = '>'           AND TRY_CONVERT(FLOAT, pat.primary_hospital_id) >  sc.valueNumber THEN 1
                    WHEN sc.operator = '>='          AND TRY_CONVERT(FLOAT, pat.primary_hospital_id) >= sc.valueNumber THEN 1
                    WHEN sc.operator = '<'           AND TRY_CONVERT(FLOAT, pat.primary_hospital_id) <  sc.valueNumber THEN 1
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
                            WHEN sc.operator = '='   AND CAST(pat.date_of_birth AS DATE) =  sc.valueDate THEN 1
                            WHEN sc.operator = '!='  AND CAST(pat.date_of_birth AS DATE) <> sc.valueDate THEN 1
                            WHEN sc.operator = '>'   AND CAST(pat.date_of_birth AS DATE) >  sc.valueDate THEN 1
                            WHEN sc.operator = '>='  AND CAST(pat.date_of_birth AS DATE) >= sc.valueDate THEN 1
                            WHEN sc.operator = '<'   AND CAST(pat.date_of_birth AS DATE) <  sc.valueDate THEN 1
                            WHEN sc.operator = '<='  AND CAST(pat.date_of_birth AS DATE) <= sc.valueDate THEN 1
                            ELSE 0
                        END
                    WHEN sc.operator = 'IS NULL'     AND pat.date_of_birth IS NULL THEN 1
                    WHEN sc.operator = 'IS NOT NULL' AND pat.date_of_birth IS NOT NULL THEN 1
                    ELSE 0
                END
            ELSE 0
        END AS conditionMatch
    FROM #candidatePv cpv
    JOIN patients pat
      ON pat.id = cpv.patient_id
    JOIN staticConditions sc
      ON 1 = 1
),
staticMatchPerPv AS (
    SELECT
        processValueId,
        CASE
            WHEN COUNT(*) = 0 THEN 1
            WHEN MAX(logic) = 'AND' AND SUM(conditionMatch) = COUNT(*) THEN 1
            WHEN MAX(logic) = 'OR'  AND SUM(conditionMatch) > 0 THEN 1
            ELSE 0
        END AS staticMatched
    FROM staticEval
    GROUP BY processValueId
)
SELECT
    cpv.processValueId,
    cpv.process_id,
    cpv.patient_id,
    cpv.created_by
INTO #matchedPv
FROM #candidatePv cpv
LEFT JOIN staticMatchPerPv sm
  ON sm.processValueId = cpv.processValueId
WHERE ISNULL(sm.staticMatched, 1) = 1;

CREATE UNIQUE CLUSTERED INDEX CX_matchedPv
    ON #matchedPv(processValueId);

CREATE INDEX IX_matchedPv_processPatient
    ON #matchedPv(process_id, patient_id)
    INCLUDE (created_by);

/* --------------------------------------------------------------------------
   4. Active forms for the surviving candidates
   -------------------------------------------------------------------------- */
SELECT
    mp.processValueId,
    mp.patient_id,
    mp.process_id,
    pf.form_id,
    pf.form_position
INTO #activeForms
FROM #matchedPv mp
JOIN process_forms pf
  ON pf.process_id = mp.process_id
 AND pf.active = 1;

CREATE CLUSTERED INDEX CX_activeForms_lookup
    ON #activeForms(processValueId, form_id, patient_id);

/* --------------------------------------------------------------------------
   5. First root form value, once per process/form/patient
      The original predicate is logically equivalent to "not a child".
   -------------------------------------------------------------------------- */
SELECT
    af.processValueId,
    af.form_id,
    af.patient_id,
    MIN(fv.id) AS form_value_id
INTO #rootFormValues
FROM #activeForms af
JOIN form_values fv
  ON fv.process_value_id = af.processValueId
 AND fv.form_id = af.form_id
 AND fv.patient_id = af.patient_id
 AND fv.active = 1
WHERE NOT EXISTS (
    SELECT 1
    FROM form_form_values ffv
    WHERE ffv.child_form_value_id = fv.id
)
GROUP BY
    af.processValueId,
    af.form_id,
    af.patient_id;

CREATE UNIQUE CLUSTERED INDEX CX_rootFormValues
    ON #rootFormValues(processValueId, form_id, patient_id);

/* --------------------------------------------------------------------------
   6. Enum values for the already selected roots
      This replaces a global ProcessValueViewForEnums scan with a small, local
      lookup set. DISTINCT preserves the view's duplicate suppression.
   -------------------------------------------------------------------------- */
SELECT DISTINCT
    rv.form_value_id,
    eo.field_id,
    eo.enum_option AS enumOption
INTO #enumValues
FROM #rootFormValues rv
JOIN forms frms
  ON frms.id = rv.form_id
 AND frms.active = 1
JOIN enum_values ev
  ON ev.form_value_id = rv.form_value_id
 AND ev.active = 1
JOIN enum_options eo
  ON eo.id = ev.enum_id
 AND eo.active = 1
WHERE eo.enum_option IS NOT NULL;

CREATE INDEX IX_enumValues_formField
    ON #enumValues(form_value_id, field_id)
    INCLUDE (enumOption);

/* --------------------------------------------------------------------------
   7. Dynamic conditions only for static survivors
   -------------------------------------------------------------------------- */
;WITH dynamicEvalBase AS (
    SELECT
        af.processValueId,
        CAST(flds.id AS NVARCHAR(36)) AS columnLabel,
        fc.logic,
        fc.jsonKey,
        fc.operator,
        fc.rawValue,
        fc.valueDate,
        fc.valueNumber,
        flds.field_type,
        COALESCE(
            tv.value,
            enum_value.enumOption,
            CONVERT(NVARCHAR(50), ffv.child_form_value_id),
            CONVERT(NVARCHAR(50), nv.value),
            CONVERT(NVARCHAR(50), bv.value),
            CONVERT(NVARCHAR(10), dtv.start, 120)
        ) AS cmpValue,
        CAST(dtv.start AS DATE) AS cmpDate
    FROM #activeForms af
    JOIN #rootFormValues rv
      ON rv.processValueId = af.processValueId
     AND rv.form_id = af.form_id
     AND rv.patient_id = af.patient_id
    JOIN form_fields ff
      ON ff.form_id = af.form_id
     AND ff.active = 1
    JOIN fields flds
      ON flds.id = ff.field_id
     AND flds.active = 1
    JOIN #fc fc
      ON fc.fieldId = flds.id
    LEFT JOIN text_values tv
      ON tv.form_value_id = rv.form_value_id
     AND tv.field_id = flds.id
     AND tv.active = 1
    LEFT JOIN number_values nv
      ON nv.form_value_id = rv.form_value_id
     AND nv.field_id = flds.id
     AND nv.active = 1
    LEFT JOIN boolean_values bv
      ON bv.form_value_id = rv.form_value_id
     AND bv.field_id = flds.id
     AND bv.active = 1
    LEFT JOIN datetime_values dtv
      ON dtv.form_value_id = rv.form_value_id
     AND dtv.field_id = flds.id
     AND dtv.active = 1
    LEFT JOIN form_form_values ffv
      ON ffv.form_value_id = rv.form_value_id
     AND ffv.field_id = flds.id
     AND ffv.active = 1
    LEFT JOIN #enumValues enum_value
      ON enum_value.form_value_id = rv.form_value_id
     AND enum_value.field_id = flds.id
),
dynamicEval AS (
    SELECT
        dynamicEvalBase.*,
        TRY_CONVERT(FLOAT, cmpValue) AS cmpNumber
    FROM dynamicEvalBase
),
dynamicConditionMatches AS (
    SELECT
        dynamicEval.*,
        CASE
            WHEN field_type = 'date' AND cmpDate IS NOT NULL AND valueDate IS NOT NULL THEN
                CASE
                    WHEN operator = '='   AND cmpDate =  valueDate THEN 1
                    WHEN operator = '!='  AND cmpDate <> valueDate THEN 1
                    WHEN operator = '>'   AND cmpDate >  valueDate THEN 1
                    WHEN operator = '>='  AND cmpDate >= valueDate THEN 1
                    WHEN operator = '<'   AND cmpDate <  valueDate THEN 1
                    WHEN operator = '<='  AND cmpDate <= valueDate THEN 1
                    ELSE 0
                END
            WHEN operator = 'LIKE'     AND cmpValue LIKE rawValue THEN 1
            WHEN operator = 'NOT LIKE' AND cmpValue NOT LIKE rawValue THEN 1
            WHEN operator = '='        AND cmpValue = rawValue THEN 1
            WHEN operator = '!='       AND cmpValue <> rawValue THEN 1
            WHEN valueNumber IS NOT NULL AND operator = '>'  AND cmpNumber >  valueNumber THEN 1
            WHEN valueNumber IS NOT NULL AND operator = '>=' AND cmpNumber >= valueNumber THEN 1
            WHEN valueNumber IS NOT NULL AND operator = '<'  AND cmpNumber <  valueNumber THEN 1
            WHEN valueNumber IS NOT NULL AND operator = '<=' AND cmpNumber <= valueNumber THEN 1
            WHEN operator = 'IS NULL'     AND cmpValue IS NULL THEN 1
            WHEN operator = 'IS NOT NULL' AND cmpValue IS NOT NULL THEN 1
            ELSE 0
        END AS conditionMatch
    FROM dynamicEval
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
            WHEN COUNT(*) = 0 THEN 1
            WHEN SUM(labelMatched) = COUNT(*) THEN 1
            ELSE 0
        END AS dynamicMatched
    FROM dynamicLabelMatches
    GROUP BY processValueId
)
DELETE FROM #matchedPv
WHERE EXISTS (
    SELECT 1
    FROM dynamicMatchPerPv dm
    WHERE dm.processValueId = #matchedPv.processValueId
      AND dm.dynamicMatched = 0
);

/* --------------------------------------------------------------------------
   8. Build view rows once after filtering
      No OUTER APPLY per field; use the pre-selected root form value.
   -------------------------------------------------------------------------- */
SELECT
    mp.processValueId AS process_value_id,
    mp.created_by,
    mp.patient_id,
    pat.primary_hospital_id,
    pat.first_name,
    pat.last_name,
    pat.date_of_birth,
    pat.sex,
    pf.form_id,
    pf.form_position,
    field_row.id AS field_id,
    field_row.field_label,
    field_row.field_name,
    field_row.field_abbreviation,
    field_row.field_type,
    ff.field_position,
    field_row.active AS field_active,
    text_value.value AS text_value,
    bool_value.value AS bool_value,
    date_value.start AS date_value,
    number_value.value AS number_value,
    enum_value.enumOption AS enum_value,
    COALESCE(
        text_value.value,
        enum_value.enumOption,
        CONVERT(NVARCHAR(50), number_value.value),
        CONVERT(NVARCHAR(50), bool_value.value),
        CONVERT(NVARCHAR(10), date_value.start, 120)
    ) AS sortable_value
INTO #viewRows
FROM #matchedPv mp
INNER JOIN patients pat
    ON pat.id = mp.patient_id
INNER JOIN process_forms pf
    ON pf.process_id = mp.process_id
   AND pf.active = 1
INNER JOIN form_fields ff
    ON ff.form_id = pf.form_id
   AND ff.active = 1
INNER JOIN fields field_row
    ON field_row.id = ff.field_id
   AND field_row.active = 1
LEFT JOIN #rootFormValues rv
    ON rv.processValueId = mp.processValueId
   AND rv.form_id = pf.form_id
   AND rv.patient_id = mp.patient_id
LEFT JOIN text_values text_value
    ON text_value.form_value_id = rv.form_value_id
   AND text_value.field_id = field_row.id
   AND text_value.active = 1
LEFT JOIN number_values number_value
    ON number_value.form_value_id = rv.form_value_id
   AND number_value.field_id = field_row.id
   AND number_value.active = 1
LEFT JOIN boolean_values bool_value
    ON bool_value.form_value_id = rv.form_value_id
   AND bool_value.field_id = field_row.id
   AND bool_value.active = 1
LEFT JOIN datetime_values date_value
    ON date_value.form_value_id = rv.form_value_id
   AND date_value.field_id = field_row.id
   AND date_value.active = 1
LEFT JOIN #enumValues enum_value
    ON enum_value.form_value_id = rv.form_value_id
   AND enum_value.field_id = field_row.id;

CREATE CLUSTERED INDEX CX_viewRows_processValue
    ON #viewRows(process_value_id, form_position, field_position, field_id);

/* --------------------------------------------------------------------------
   9. Rank patients once, then page
   -------------------------------------------------------------------------- */
SELECT
    ranked.process_value_id,
    ROW_NUMBER() OVER (
        ORDER BY
            CASE WHEN @sortDescending = 0 THEN ranked.sort_value END ASC,
            CASE WHEN @sortDescending = 1 THEN ranked.sort_value END DESC,
            ranked.process_value_id ASC
    ) AS page_position
INTO #rankedPatients
FROM (
    SELECT
        view_row.process_value_id,
        CASE
            WHEN @dynamicSort = 1 THEN
                MAX(CASE
                    WHEN view_row.field_id = @sortFieldId
                    THEN view_row.sortable_value
                END)
            WHEN @sortColumnLower = 'processid' THEN CONVERT(NVARCHAR(36), @processId)
            WHEN @sortColumnLower = 'createdby' THEN MAX(CONVERT(NVARCHAR(36), view_row.created_by))
            WHEN @sortColumnLower = 'patientid' THEN MAX(CONVERT(NVARCHAR(36), view_row.patient_id))
            WHEN @sortColumnLower = 'primary_hospital_id' THEN MAX(view_row.primary_hospital_id)
            WHEN @sortColumnLower = 'first_name' THEN MAX(view_row.first_name)
            WHEN @sortColumnLower = 'last_name' THEN MAX(view_row.last_name)
            WHEN @sortColumnLower = 'date_of_birth' THEN CONVERT(NVARCHAR(10), MAX(view_row.date_of_birth), 120)
            WHEN @sortColumnLower = 'sex' THEN MAX(view_row.sex)
            ELSE CONVERT(NVARCHAR(36), view_row.process_value_id)
        END AS sort_value
    FROM #viewRows view_row
    GROUP BY
        view_row.process_value_id
) ranked
OPTION (RECOMPILE);

CREATE UNIQUE CLUSTERED INDEX CX_rankedPatients_page
    ON #rankedPatients(page_position);

CREATE INDEX IX_rankedPatients_processValue
    ON #rankedPatients(process_value_id);

/* --------------------------------------------------------------------------
   10. Return only the requested patient page, then expand to fields/identifiers
   -------------------------------------------------------------------------- */
SELECT
    page.page_position,
    view_row.process_value_id,
    view_row.patient_id,
    view_row.primary_hospital_id,
    view_row.first_name,
    view_row.last_name,
    view_row.date_of_birth,
    view_row.sex,
    view_row.form_id,
    view_row.form_position,
    view_row.field_id,
    view_row.field_label,
    view_row.field_name,
    view_row.field_abbreviation,
    view_row.field_type,
    view_row.field_position,
    view_row.field_active,
    view_row.text_value,
    view_row.bool_value,
    view_row.date_value,
    view_row.number_value,
    view_row.enum_value,
    identifier_row.type AS identifier_type,
    identifier_row.value AS identifier_value
FROM #rankedPatients page
INNER JOIN #viewRows view_row
    ON view_row.process_value_id = page.process_value_id
LEFT JOIN patient_identifiers identifier_row
    ON identifier_row.patient_id = view_row.patient_id
WHERE page.page_position > @offsetRows
  AND (@fetchRows IS NULL OR page.page_position <= @offsetRows + @fetchRows)
ORDER BY
    page.page_position,
    view_row.form_position,
    view_row.field_position,
    identifier_row.type,
    identifier_row.value;
