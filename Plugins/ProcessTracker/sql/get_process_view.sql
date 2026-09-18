DECLARE @processId UNIQUEIDENTIFIER = @p1;
DECLARE @filterJson NVARCHAR(MAX) = @p2;
DECLARE @sortColumn NVARCHAR(100) = @p3;
DECLARE @dynamicSort BIT = @p4;
DECLARE @sortDescending BIT = @p5;
DECLARE @offsetRows BIGINT = @p6;
DECLARE @fetchRows BIGINT = @p7;

IF OBJECT_ID('tempdb..#fc') IS NOT NULL DROP TABLE #fc;

CREATE TABLE #fc (
    columnLabel NVARCHAR(100) NOT NULL,
    logic NVARCHAR(10) NOT NULL,
    jsonKey NVARCHAR(100) NULL,
    operator NVARCHAR(20) NULL,
    rawValue NVARCHAR(200) NULL,
    valueDate DATE NULL,
    valueNumber FLOAT NULL
);

INSERT INTO #fc (
    columnLabel,
    logic,
    jsonKey,
    operator,
    rawValue,
    valueDate,
    valueNumber
)
SELECT
    CAST(JSON_VALUE(f.value,'$.columnLabel') AS NVARCHAR(100)) AS columnLabel,
    CAST(ISNULL(JSON_VALUE(f.value,'$.logic'),'AND') AS NVARCHAR(10)) AS logic,
    CAST(JSON_VALUE(c.value,'$.jsonKey') AS NVARCHAR(100)) AS jsonKey,
    CAST(JSON_VALUE(c.value,'$.operator') AS NVARCHAR(20)) AS operator,
    CAST(JSON_VALUE(c.value,'$.value') AS NVARCHAR(200)) AS rawValue,
    TRY_CONVERT(DATE, JSON_VALUE(c.value,'$.value')) AS valueDate,
    TRY_CONVERT(FLOAT, JSON_VALUE(c.value,'$.value')) AS valueNumber
FROM OPENJSON(ISNULL(@filterJson,'[]')) f
CROSS APPLY OPENJSON(f.value,'$.conditions') c;

CREATE INDEX IX_fc_label
ON #fc(columnLabel)
INCLUDE (logic, jsonKey, operator, rawValue, valueDate, valueNumber);

;WITH candidatePv AS (
    SELECT
        pv.id AS processValueId,
        pv.process_id,
        pv.patient_id,
        pv.created_by
    FROM process_values pv
    WHERE pv.active = 1
      AND pv.process_id = @processId
      AND EXISTS (SELECT 1 FROM users creator WHERE creator.id = pv.created_by)
),

staticConditions AS (
    SELECT *
    FROM #fc
    WHERE columnLabel = 'STATIC'
),

staticEval AS (
    SELECT
        cpv.processValueId,
        sc.logic,
        sc.jsonKey,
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
                            WHEN sc.operator = '='  AND CAST(pat.date_of_birth AS DATE) = sc.valueDate THEN 1
                            WHEN sc.operator = '!=' AND CAST(pat.date_of_birth AS DATE) <> sc.valueDate THEN 1
                            WHEN sc.operator = '>'  AND CAST(pat.date_of_birth AS DATE) > sc.valueDate THEN 1
                            WHEN sc.operator = '>=' AND CAST(pat.date_of_birth AS DATE) >= sc.valueDate THEN 1
                            WHEN sc.operator = '<'  AND CAST(pat.date_of_birth AS DATE) < sc.valueDate THEN 1
                            WHEN sc.operator = '<=' AND CAST(pat.date_of_birth AS DATE) <= sc.valueDate THEN 1
                            ELSE 0
                        END
                    WHEN sc.operator = 'IS NULL'     AND pat.date_of_birth IS NULL THEN 1
                    WHEN sc.operator = 'IS NOT NULL' AND pat.date_of_birth IS NOT NULL THEN 1
                    ELSE 0
                END
            ELSE 0
        END AS conditionMatch
    FROM candidatePv cpv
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
),

filteredFieldIds AS (
    SELECT DISTINCT TRY_CONVERT(UNIQUEIDENTIFIER, columnLabel) AS fieldId, columnLabel
    FROM #fc
    WHERE columnLabel <> 'STATIC'
      AND TRY_CONVERT(UNIQUEIDENTIFIER, columnLabel) IS NOT NULL
),

activeForms AS (
    SELECT
        cpv.processValueId,
        cpv.patient_id,
        cpv.process_id,
        pf.form_id
    FROM candidatePv cpv
    JOIN process_forms pf
      ON pf.process_id = cpv.process_id
     AND pf.active = 1
),

rootFormValues AS (
    SELECT
        fv.process_value_id,
        fv.form_id,
        fv.patient_id,
        fv.id AS form_value_id,
        ROW_NUMBER() OVER (
            PARTITION BY fv.process_value_id, fv.form_id, fv.patient_id
            ORDER BY fv.id
        ) AS rn
    FROM form_values fv
    JOIN activeForms af
      ON af.processValueId = fv.process_value_id
     AND af.form_id = fv.form_id
     AND af.patient_id = fv.patient_id
    WHERE fv.active = 1
      AND (
            NOT EXISTS (
                SELECT 1
                FROM form_form_values x
                WHERE x.form_value_id = fv.id
                   OR x.child_form_value_id = fv.id
            )
         OR (
                EXISTS (
                    SELECT 1
                    FROM form_form_values x
                    WHERE x.form_value_id = fv.id
                )
            AND NOT EXISTS (
                    SELECT 1
                    FROM form_form_values x
                    WHERE x.child_form_value_id = fv.id
                )
            )
      )
),

dynamicEval AS (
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
            ev.enumValue,
            CONVERT(NVARCHAR(50), ffv.child_form_value_id),
            CONVERT(NVARCHAR(50), nv.value),
            CONVERT(NVARCHAR(50), bv.value),
            CONVERT(NVARCHAR(10), dtv.start, 120)
        ) AS cmpValue,
        CAST(dtv.start AS DATE) AS cmpDate
    FROM activeForms af
    JOIN rootFormValues rv
      ON rv.process_value_id = af.processValueId
     AND rv.form_id = af.form_id
     AND rv.patient_id = af.patient_id
     AND rv.rn = 1
    JOIN form_fields ff
      ON ff.form_id = af.form_id
     AND ff.active = 1
    JOIN fields flds
      ON flds.id = ff.field_id
     AND flds.active = 1
    JOIN filteredFieldIds ffi
      ON ffi.fieldId = flds.id
    JOIN #fc fc
      ON fc.columnLabel = CAST(flds.id AS NVARCHAR(36))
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
    LEFT JOIN ProcessValueViewForEnums ev
      ON ev.process_value_id = af.processValueId
     AND ev.fieldId = flds.id
),

dynamicConditionMatches AS (
    SELECT *,
        CASE
            WHEN field_type = 'date' AND cmpDate IS NOT NULL AND valueDate IS NOT NULL THEN
                CASE
                    WHEN operator = '='  AND cmpDate = valueDate THEN 1
                    WHEN operator = '!=' AND cmpDate <> valueDate THEN 1
                    WHEN operator = '>'  AND cmpDate > valueDate THEN 1
                    WHEN operator = '>=' AND cmpDate >= valueDate THEN 1
                    WHEN operator = '<'  AND cmpDate < valueDate THEN 1
                    WHEN operator = '<=' AND cmpDate <= valueDate THEN 1
                    ELSE 0
                END
            WHEN operator = 'LIKE'     AND cmpValue LIKE rawValue THEN 1
            WHEN operator = 'NOT LIKE' AND cmpValue NOT LIKE rawValue THEN 1
            WHEN operator = '='        AND cmpValue = rawValue THEN 1
            WHEN operator = '!='       AND cmpValue <> rawValue THEN 1
            WHEN valueNumber IS NOT NULL AND operator = '>'  AND TRY_CONVERT(FLOAT, cmpValue) >  valueNumber THEN 1
            WHEN valueNumber IS NOT NULL AND operator = '>=' AND TRY_CONVERT(FLOAT, cmpValue) >= valueNumber THEN 1
            WHEN valueNumber IS NOT NULL AND operator = '<'  AND TRY_CONVERT(FLOAT, cmpValue) <  valueNumber THEN 1
            WHEN valueNumber IS NOT NULL AND operator = '<=' AND TRY_CONVERT(FLOAT, cmpValue) <= valueNumber THEN 1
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
),

matchedPatients AS (
    SELECT cpv.processValueId
    FROM candidatePv cpv
    LEFT JOIN staticMatchPerPv sm ON sm.processValueId = cpv.processValueId
    LEFT JOIN dynamicMatchPerPv dm ON dm.processValueId = cpv.processValueId
    WHERE ISNULL(sm.staticMatched, 1) = 1
      AND ISNULL(dm.dynamicMatched, 1) = 1
),

viewRows AS (
    SELECT
        cpv.processValueId AS process_value_id,
        cpv.created_by,
        cpv.patient_id,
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
        enum_value.enumValue AS enum_value,
        COALESCE(
            text_value.value,
            enum_value.enumValue,
            CONVERT(NVARCHAR(50), number_value.value),
            CONVERT(NVARCHAR(50), bool_value.value),
            CONVERT(NVARCHAR(10), date_value.start, 120)
        ) AS sortable_value
    FROM candidatePv cpv
    INNER JOIN matchedPatients matched
        ON matched.processValueId = cpv.processValueId
    INNER JOIN patients pat
        ON pat.id = cpv.patient_id
    INNER JOIN process_forms pf
        ON pf.process_id = cpv.process_id
       AND pf.active = 1
    INNER JOIN form_fields ff
        ON ff.form_id = pf.form_id
       AND ff.active = 1
    INNER JOIN fields field_row
        ON field_row.id = ff.field_id
       AND field_row.active = 1
    OUTER APPLY (
        SELECT TOP (1) form_value.*
        FROM form_values form_value
        WHERE form_value.process_value_id = cpv.processValueId
          AND form_value.form_id = pf.form_id
          AND form_value.patient_id = cpv.patient_id
          AND form_value.active = 1
          AND (
                NOT EXISTS (
                    SELECT 1
                    FROM form_form_values relation
                    WHERE relation.form_value_id = form_value.id
                       OR relation.child_form_value_id = form_value.id
                )
                OR (
                    EXISTS (
                        SELECT 1
                        FROM form_form_values relation
                        WHERE relation.form_value_id = form_value.id
                    )
                    AND NOT EXISTS (
                        SELECT 1
                        FROM form_form_values relation
                        WHERE relation.child_form_value_id = form_value.id
                    )
                )
          )
        ORDER BY form_value.id
    ) selected_form_value
    LEFT JOIN text_values text_value
        ON text_value.form_value_id = selected_form_value.id
       AND text_value.field_id = field_row.id
       AND text_value.active = 1
    LEFT JOIN number_values number_value
        ON number_value.form_value_id = selected_form_value.id
       AND number_value.field_id = field_row.id
       AND number_value.active = 1
    LEFT JOIN boolean_values bool_value
        ON bool_value.form_value_id = selected_form_value.id
       AND bool_value.field_id = field_row.id
       AND bool_value.active = 1
    LEFT JOIN datetime_values date_value
        ON date_value.form_value_id = selected_form_value.id
       AND date_value.field_id = field_row.id
       AND date_value.active = 1
    LEFT JOIN ProcessValueViewForEnums enum_value
        ON enum_value.process_value_id = cpv.processValueId
       AND enum_value.fieldId = field_row.id
),

patientRows AS (
    SELECT
        view_row.process_value_id,
        view_row.patient_id,
        view_row.primary_hospital_id,
        view_row.first_name,
        view_row.last_name,
        view_row.date_of_birth,
        view_row.sex,
        CASE
            WHEN @dynamicSort = 1 THEN
                MAX(CASE
                    WHEN CONVERT(NVARCHAR(36), view_row.field_id) = @sortColumn
                    THEN view_row.sortable_value
                END)
            WHEN LOWER(@sortColumn) = 'processid' THEN CONVERT(NVARCHAR(36), @processId)
            WHEN LOWER(@sortColumn) = 'createdby' THEN CONVERT(NVARCHAR(36), view_row.created_by)
            WHEN LOWER(@sortColumn) = 'patientid' THEN CONVERT(NVARCHAR(36), view_row.patient_id)
            WHEN LOWER(@sortColumn) = 'primary_hospital_id' THEN view_row.primary_hospital_id
            WHEN LOWER(@sortColumn) = 'first_name' THEN view_row.first_name
            WHEN LOWER(@sortColumn) = 'last_name' THEN view_row.last_name
            WHEN LOWER(@sortColumn) = 'date_of_birth' THEN CONVERT(NVARCHAR(10), view_row.date_of_birth, 120)
            WHEN LOWER(@sortColumn) = 'sex' THEN view_row.sex
            ELSE CONVERT(NVARCHAR(36), view_row.process_value_id)
        END AS sort_value
    FROM viewRows view_row
    GROUP BY
        view_row.process_value_id,
        view_row.created_by,
        view_row.patient_id,
        view_row.primary_hospital_id,
        view_row.first_name,
        view_row.last_name,
        view_row.date_of_birth,
        view_row.sex
),

rankedPatients AS (
    SELECT
        patient_row.*,
        ROW_NUMBER() OVER (
            ORDER BY
                CASE WHEN @sortDescending = 0 THEN patient_row.sort_value END ASC,
                CASE WHEN @sortDescending = 1 THEN patient_row.sort_value END DESC,
                patient_row.process_value_id ASC
        ) AS page_position
    FROM patientRows patient_row
),

pagedPatients AS (
    SELECT *
    FROM rankedPatients
    WHERE page_position > @offsetRows
      AND (@fetchRows IS NULL OR page_position <= @offsetRows + @fetchRows)
)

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
FROM pagedPatients page
INNER JOIN viewRows view_row
    ON view_row.process_value_id = page.process_value_id
LEFT JOIN patient_identifiers identifier_row
    ON identifier_row.patient_id = view_row.patient_id
ORDER BY
    page.page_position,
    view_row.form_position,
    view_row.field_position,
    identifier_row.type,
    identifier_row.value;
