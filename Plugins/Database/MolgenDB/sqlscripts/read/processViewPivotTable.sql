DECLARE @filterJson NVARCHAR(MAX) = N'[{{filterconditions}}]';

--------------------------------------------------------
-- 1. JSON-Filter in temporäre Tabelle parsen
--------------------------------------------------------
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

INSERT INTO #fc(columnLabel, logic, jsonKey, operator, rawValue, valueDate, valueNumber)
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

CREATE INDEX IX_fc_label ON #fc(columnLabel);

--------------------------------------------------------
-- 2. Basiswerte vorberechnen OHNE JSON
--    created_by wird direkt hier gefiltert
--------------------------------------------------------
WITH baseValues AS (
    SELECT
        pv.process_id AS processId,
        pv.created_by AS createdBy,
        pv.id AS processValueId,
        pat.id AS patientId,
        pat.primary_hospital_id,
        pat.first_name,
        pat.last_name,
        pat.date_of_birth,
        pat.sex,
        pf.form_id,
        pf.form_position,
        fv.id AS formValueId,
        CAST(flds.id AS NVARCHAR(36)) AS columnLabel,
        flds.id AS fieldId,
        flds.field_label,
        flds.field_name,
        flds.field_abbreviation,
        flds.field_type AS fieldType,
        ff.field_mandatory,
        ff.field_position,
        flds.active AS fieldActive,
        COALESCE(
            tv.value,
            ev.enumValue,
            CONVERT(NVARCHAR(50), nv.value),
            CONVERT(NVARCHAR(50), bv.value),
            CONVERT(NVARCHAR(10), dtv.start, 120)
        ) AS compareValue,
        CAST(dtv.start AS DATE) AS dateCompareValue
    FROM process_values pv
    JOIN patients pat
      ON pat.id = pv.patient_id
    JOIN process_forms pf
      ON pf.process_id = pv.process_id
     AND pf.active = 1
    JOIN form_fields ff
      ON ff.form_id = pf.form_id
     AND ff.active = 1
    JOIN fields flds
      ON flds.id = ff.field_id
     AND flds.active = 1
    LEFT JOIN ProcessValueViewForEnums ev
      ON ev.process_value_id = pv.id
     AND ev.fieldId = flds.id

    OUTER APPLY (
        SELECT TOP (1) fv.*
        FROM form_values fv
        WHERE fv.process_value_id = pv.id
          AND fv.form_id = pf.form_id
          AND fv.patient_id = pv.patient_id
          AND fv.active = 1
          AND (
                NOT EXISTS (
                    SELECT 1
                    FROM form_form_values ffv
                    WHERE ffv.form_value_id = fv.id
                       OR ffv.child_form_value_id = fv.id
                )
                OR (
                    EXISTS (
                        SELECT 1
                        FROM form_form_values ffv
                        WHERE ffv.form_value_id = fv.id
                    )
                    AND NOT EXISTS (
                        SELECT 1
                        FROM form_form_values ffv2
                        WHERE ffv2.child_form_value_id = fv.id
                    )
                )
          )
        ORDER BY fv.id
    ) AS fv

    LEFT JOIN text_values tv
      ON tv.form_value_id = fv.id
     AND tv.field_id = flds.id
     AND tv.active = 1
    LEFT JOIN number_values nv
      ON nv.form_value_id = fv.id
     AND nv.field_id = flds.id
     AND nv.active = 1
    LEFT JOIN boolean_values bv
      ON bv.form_value_id = fv.id
     AND bv.field_id = flds.id
     AND bv.active = 1
    LEFT JOIN datetime_values dtv
      ON dtv.form_value_id = fv.id
     AND dtv.field_id = flds.id
     AND dtv.active = 1
    WHERE pv.active = 1
      AND pv.process_id IN ({})
      AND pv.created_by IN ({})
),

--------------------------------------------------------
-- 3. STATIC-Felder direkt ableiten
--------------------------------------------------------
staticValues AS (
    SELECT
        processId,
        createdBy,
        processValueId,
        patientId,
        primary_hospital_id,
        first_name,
        last_name,
        date_of_birth,
        sex,
        NULL AS form_id,
        NULL AS form_position,
        NULL AS formValueId,
        'STATIC' AS columnLabel,
        NULL AS fieldId,
        NULL AS field_label,
        NULL AS field_name,
        NULL AS field_abbreviation,
        NULL AS fieldType,
        NULL AS field_mandatory,
        NULL AS field_position,
        NULL AS fieldActive,
        NULL AS compareValue,
        NULL AS dateCompareValue
    FROM baseValues
    GROUP BY
        processId,
        createdBy,
        processValueId,
        patientId,
        primary_hospital_id,
        first_name,
        last_name,
        date_of_birth,
        sex
),

--------------------------------------------------------
-- 4. Alle Werte + Vergleichswerte
--------------------------------------------------------
allValues AS (
    SELECT
        v.*,
        fc.jsonKey,
        fc.operator,
        fc.logic,
        fc.rawValue,
        fc.valueDate,
        fc.valueNumber,
        CASE
            WHEN v.fieldType = 'date' THEN v.dateCompareValue
            WHEN v.columnLabel = 'STATIC' AND fc.jsonKey = 'date_of_birth' THEN CAST(v.date_of_birth AS DATE)
        END AS cmpDate,
        CASE
            WHEN v.columnLabel = 'STATIC' THEN
                CASE fc.jsonKey
                    WHEN 'first_name' THEN v.first_name
                    WHEN 'last_name' THEN v.last_name
                    WHEN 'sex' THEN v.sex
                    WHEN 'primary_hospital_id' THEN CAST(v.primary_hospital_id AS NVARCHAR(50))
                    WHEN 'date_of_birth' THEN CONVERT(NVARCHAR(10), v.date_of_birth, 120)
                END
            ELSE v.compareValue
        END AS cmpValue
    FROM (
        SELECT * FROM baseValues
        UNION ALL
        SELECT * FROM staticValues
    ) v
    LEFT JOIN #fc fc
      ON v.columnLabel = fc.columnLabel
),

--------------------------------------------------------
-- 5. Bedingungen auswerten
--------------------------------------------------------
evaluatedConditions AS (
    SELECT *,
        CASE
            WHEN jsonKey IS NULL THEN 1

            WHEN cmpDate IS NOT NULL AND valueDate IS NOT NULL THEN
                CASE operator
                    WHEN '='  THEN IIF(cmpDate = valueDate, 1, 0)
                    WHEN '!=' THEN IIF(cmpDate <> valueDate, 1, 0)
                    WHEN '>'  THEN IIF(cmpDate > valueDate, 1, 0)
                    WHEN '>=' THEN IIF(cmpDate >= valueDate, 1, 0)
                    WHEN '<'  THEN IIF(cmpDate < valueDate, 1, 0)
                    WHEN '<=' THEN IIF(cmpDate <= valueDate, 1, 0)
                END

            WHEN operator = 'LIKE'     THEN IIF(cmpValue COLLATE DATABASE_DEFAULT LIKE rawValue, 1, 0)
            WHEN operator = 'NOT LIKE' THEN IIF(cmpValue COLLATE DATABASE_DEFAULT NOT LIKE rawValue, 1, 0)
            WHEN operator = '='        THEN IIF(cmpValue COLLATE DATABASE_DEFAULT = rawValue, 1, 0)
            WHEN operator = '!='       THEN IIF(cmpValue COLLATE DATABASE_DEFAULT <> rawValue, 1, 0)

            WHEN valueNumber IS NOT NULL THEN
                CASE operator
                    WHEN '>'  THEN IIF(TRY_CONVERT(FLOAT, cmpValue) > valueNumber, 1, 0)
                    WHEN '>=' THEN IIF(TRY_CONVERT(FLOAT, cmpValue) >= valueNumber, 1, 0)
                    WHEN '<'  THEN IIF(TRY_CONVERT(FLOAT, cmpValue) < valueNumber, 1, 0)
                    WHEN '<=' THEN IIF(TRY_CONVERT(FLOAT, cmpValue) <= valueNumber, 1, 0)
                END

            WHEN operator = 'IS NULL'     THEN IIF(cmpValue IS NULL, 1, 0)
            WHEN operator = 'IS NOT NULL' THEN IIF(cmpValue IS NOT NULL, 1, 0)

            ELSE 0
        END AS conditionMatch
    FROM allValues
),

--------------------------------------------------------
-- 6. AND/OR pro Label
--------------------------------------------------------
labelMatches AS (
    SELECT
        processValueId,
        columnLabel,
        logic,
        COUNT(jsonKey) AS totalConditions,
        SUM(conditionMatch) AS matchedConditions,
        CASE
            WHEN COUNT(jsonKey) = 0 THEN 1
            WHEN logic = 'AND' AND SUM(conditionMatch) = COUNT(jsonKey) THEN 1
            WHEN logic = 'OR'  AND SUM(conditionMatch) > 0 THEN 1
            ELSE 0
        END AS labelMatched
    FROM evaluatedConditions
    GROUP BY processValueId, columnLabel, logic
),

--------------------------------------------------------
-- 7. AND über alle Labels pro Patient
--------------------------------------------------------
patientMatches AS (
    SELECT
        processValueId,
        CASE WHEN SUM(labelMatched) = COUNT(*) THEN 1 ELSE 0 END AS patientMatched
    FROM labelMatches
    GROUP BY processValueId
),

--------------------------------------------------------
-- 8. Gefilterte Patienten
--------------------------------------------------------
filteredPatients AS (
    SELECT processValueId
    FROM patientMatches
    WHERE patientMatched = 1
),

--------------------------------------------------------
-- 9. Ausgabezeilen NUR für gefilterte Patienten
--    JSON wird erst hier erzeugt
--------------------------------------------------------
outputDynamicRows AS (
    SELECT DISTINCT
        bv.processValueId,
        bv.processId,
        bv.createdBy,
        bv.patientId,
        bv.primary_hospital_id,
        bv.first_name,
        bv.last_name,
        bv.date_of_birth,
        bv.sex,
        bv.columnLabel,
        (
            SELECT
                bv.form_id AS formId,
                bv.form_position AS formPos,
                bv.fieldId AS fieldId,
                bv.field_label AS fieldLabel,
                bv.field_name AS fieldName,
                bv.field_abbreviation AS fieldAbbreviation,
                bv.fieldType AS fieldType,
                bv.field_mandatory AS fieldMandatory,
                bv.field_position AS fieldPos,
                bv.fieldActive AS fieldActive,
                fov.formValueId AS parentFormValueId,
                tv2.value AS textvalue,
                bv2.value AS boolvalue,
                dtv2.start AS datevalue,
                nv2.value AS numbervalue,
                ev2.enumValue AS enumvalue
            FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
        ) AS fieldJson
    FROM baseValues bv
    JOIN filteredPatients fp
      ON fp.processValueId = bv.processValueId
    LEFT JOIN FieldOptionChildFormView fov
      ON fov.formId = bv.form_id
     AND fov.active = 1
    LEFT JOIN text_values tv2
      ON tv2.form_value_id = bv.formValueId
     AND tv2.field_id = bv.fieldId
     AND tv2.active = 1
    LEFT JOIN number_values nv2
      ON nv2.form_value_id = bv.formValueId
     AND nv2.field_id = bv.fieldId
     AND nv2.active = 1
    LEFT JOIN boolean_values bv2
      ON bv2.form_value_id = bv.formValueId
     AND bv2.field_id = bv.fieldId
     AND bv2.active = 1
    LEFT JOIN datetime_values dtv2
      ON dtv2.form_value_id = bv.formValueId
     AND dtv2.field_id = bv.fieldId
     AND dtv2.active = 1
    LEFT JOIN ProcessValueViewForEnums ev2
      ON ev2.process_value_id = bv.processValueId
     AND ev2.fieldId = bv.fieldId
),

outputStaticRows AS (
    SELECT DISTINCT
        sv.processValueId,
        sv.processId,
        sv.createdBy,
        sv.patientId,
        sv.primary_hospital_id,
        sv.first_name,
        sv.last_name,
        sv.date_of_birth,
        sv.sex,
        sv.columnLabel,
        (
            SELECT
                sv.first_name,
                sv.last_name,
                sv.primary_hospital_id,
                sv.sex,
                CONVERT(VARCHAR(10), sv.date_of_birth, 120) AS date_of_birth
            FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
        ) AS fieldJson
    FROM staticValues sv
    JOIN filteredPatients fp
      ON fp.processValueId = sv.processValueId
),

allOutputRows AS (
    SELECT * FROM outputDynamicRows
    UNION ALL
    SELECT * FROM outputStaticRows
),

--------------------------------------------------------
-- 10. Aggregation für Pivot
--------------------------------------------------------
aggregatedFieldValues AS (
    SELECT
        aor.processValueId AS Id,
        MAX(aor.processId) AS processId,
        MAX(aor.createdBy) AS createdBy,
        MAX(aor.patientId) AS patientId,
        MAX(aor.primary_hospital_id) AS primary_hospital_id,
        MAX(aor.first_name) AS first_name,
        MAX(aor.last_name) AS last_name,
        MAX(aor.date_of_birth) AS date_of_birth,
        MAX(aor.sex) AS sex,
        aor.columnLabel,
        CASE
            WHEN COUNT(*) = 1 THEN MAX(aor.fieldJson)
            ELSE '[' + STRING_AGG(aor.fieldJson, ',') + ']'
        END AS aggregated_value
    FROM allOutputRows aor
    GROUP BY aor.processValueId, aor.columnLabel
)

--------------------------------------------------------
-- 11. Pivot (template-kompatibel)
--------------------------------------------------------
SELECT *
FROM (
    SELECT *
    FROM aggregatedFieldValues
    PIVOT (
        MAX(aggregated_value)
        FOR columnLabel IN (
            [STATIC], {}
        )
    ) AS final
) final
{{ordering}}
{{rowlimitation}}
