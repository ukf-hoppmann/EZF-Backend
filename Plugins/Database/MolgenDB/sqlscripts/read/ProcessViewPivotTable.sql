DECLARE @processId uniqueidentifier = {};
DECLARE @filterJson NVARCHAR(MAX) = N'[{{filterconditions}}]';

-- DECLARE @filterJson NVARCHAR(MAX) = N'[]';
-- DECLARE @filterJson NVARCHAR(MAX) = N'
-- [
--   {
--     "columnLabel": "STATIC",
--     "logic": "OR",
--     "conditions": [
--       { "jsonKey": "first_name", "operator": "LIKE", "value": "%Jam%" },
--       { "jsonKey": "last_name", "operator": "=", "value": "bon" }
--     ]
--   },
--   {
--     "columnLabel": "4EB34BBC-750C-4F55-B7AD-860D2D6B205F",
--     "logic": "OR",
--     "conditions": [
--       { "jsonKey": "textvalue", "operator": "LIKE", "value": "%li%" },
--       { "jsonKey": "textvalue", "operator": "LIKE", "value": "%tö%" }
--     ]
--   }
-- ]
-- ';

--------------------------------------------------------
-- 1. Basiswerte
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
        CAST(flds.id AS NVARCHAR(36)) AS columnLabel,
        COALESCE(tv.value, ev.enumValue, CONVERT(NVARCHAR(50), nv.value), CONVERT(NVARCHAR(50), bv.value), CONVERT(NVARCHAR(10), dtv.start, 120)) AS compareValue,
        (
            SELECT
                pf.form_id AS formId,
                pf.form_position AS formPos,
                flds.id AS fieldId,
                flds.field_label AS fieldLabel,
                flds.field_name AS fieldName,
                flds.field_abbreviation AS fieldAbbreviation,
                flds.field_type AS fieldType,
                ff.field_mandatory AS fieldMandatory,
                ff.field_position AS fieldPos,
                flds.active AS fieldActive,
                tv.value AS textvalue,
                bv.value AS boolvalue,
                dtv.start AS datevalue,
                nv.value AS numbervalue,
                ev.enumValue AS enumvalue
            FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
        ) AS fieldJson
    FROM process_values pv
    JOIN patients pat ON pat.id = pv.patient_id
    JOIN process_forms pf ON pf.process_id = pv.process_id AND pf.active = 1
    JOIN form_fields ff ON ff.form_id = pf.form_id
    JOIN fields flds ON flds.id = ff.field_id AND flds.active = 1
    LEFT JOIN ProcessValueViewForEnums ev ON ev.process_value_id = pv.id AND ev.fieldId = flds.id
    LEFT JOIN form_values fv ON fv.process_value_id = pv.id AND fv.form_id = pf.form_id AND fv.patient_id = pat.id AND fv.active = 1
    LEFT JOIN text_values tv ON tv.form_value_id = fv.id AND tv.field_id = flds.id AND tv.active = 1
    LEFT JOIN number_values nv ON nv.form_value_id = fv.id AND nv.field_id = flds.id AND nv.active = 1
    LEFT JOIN boolean_values bv ON bv.form_value_id = fv.id AND bv.field_id = flds.id AND bv.active = 1
    LEFT JOIN datetime_values dtv ON dtv.form_value_id = fv.id AND dtv.field_id = flds.id AND dtv.active = 1
    WHERE pv.active = 1 AND pv.process_id = @processId
),

--------------------------------------------------------
-- 2. STATIC-Feld
--------------------------------------------------------
staticValues AS (
    SELECT
        processId, createdBy, processValueId, patientId, primary_hospital_id,
        first_name, last_name, date_of_birth, sex,
        CAST('STATIC' AS NVARCHAR(50)) AS columnLabel,
        NULL AS compareValue,
        (
            SELECT first_name, last_name, primary_hospital_id, sex, CONVERT(VARCHAR(10), date_of_birth, 120) AS date_of_birth
            FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
        ) AS fieldJson
    FROM baseValues
    GROUP BY processId, createdBy, processValueId, patientId, primary_hospital_id, first_name, last_name, date_of_birth, sex
),

--------------------------------------------------------
-- 3. Filter normalisieren
--------------------------------------------------------
filterConditions AS (
    SELECT
        JSON_VALUE(f.value,'$.columnLabel') AS columnLabel,
        ISNULL(JSON_VALUE(f.value,'$.logic'),'AND') AS logic,
        JSON_VALUE(c.value,'$.jsonKey') AS jsonKey,
        JSON_VALUE(c.value,'$.operator') AS operator,
        JSON_VALUE(c.value,'$.value') AS value
    FROM OPENJSON(ISNULL(@filterJson,'[]')) f
    CROSS APPLY OPENJSON(f.value,'$.conditions') c
),

--------------------------------------------------------
-- 4. Alle Werte mit Filter matchen (LEFT JOIN → leerer Filter möglich)
--------------------------------------------------------
allValues AS (
    SELECT
        v.processId, v.createdBy, v.processValueId, v.patientId, v.primary_hospital_id,
        v.first_name, v.last_name, v.date_of_birth, v.sex, v.columnLabel,
        v.compareValue,

        TRY_CONVERT(DATE,
            CASE
                WHEN v.columnLabel = 'STATIC' AND fc.jsonKey = 'date_of_birth'
                    THEN CONVERT(NVARCHAR(10), v.date_of_birth, 120)
                ELSE v.compareValue
            END
        ) AS effectiveCompareDate,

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
        END AS effectiveCompareValue,

        v.fieldJson,
        fc.jsonKey, fc.operator, fc.value, fc.logic
    FROM (
        SELECT * FROM baseValues
        UNION ALL
        SELECT * FROM staticValues
    ) v
    LEFT JOIN filterConditions fc ON v.columnLabel = fc.columnLabel
),

--------------------------------------------------------
-- 5. Bedingungen auswerten
--------------------------------------------------------
evaluatedConditions AS (
    SELECT *,
        CASE
            WHEN jsonKey IS NULL THEN 1

            WHEN jsonKey = 'dateValue'
                 AND operator = '='
                 AND effectiveCompareDate = TRY_CONVERT(DATE, value) THEN 1

            WHEN jsonKey = 'dateValue'
                 AND operator = '!='
                 AND effectiveCompareDate <> TRY_CONVERT(DATE, value) THEN 1

            WHEN jsonKey = 'dateValue'
                 AND operator = '>'
                 AND effectiveCompareDate > TRY_CONVERT(DATE, value) THEN 1

            WHEN jsonKey = 'dateValue'
                 AND operator = '>='
                 AND effectiveCompareDate >= TRY_CONVERT(DATE, value) THEN 1

            WHEN jsonKey = 'dateValue'
                 AND operator = '<'
                 AND effectiveCompareDate < TRY_CONVERT(DATE, value) THEN 1

            WHEN jsonKey = 'dateValue'
                 AND operator = '<='
                 AND effectiveCompareDate <= TRY_CONVERT(DATE, value) THEN 1

            WHEN operator = 'LIKE' AND effectiveCompareValue LIKE value THEN 1
            WHEN operator = 'NOT LIKE' AND effectiveCompareValue NOT LIKE value THEN 1
            WHEN operator = '=' AND effectiveCompareValue = value THEN 1
            WHEN operator = '!=' AND effectiveCompareValue != value THEN 1
            WHEN operator = '>' AND TRY_CONVERT(FLOAT,effectiveCompareValue) > TRY_CONVERT(FLOAT,value) THEN 1
            WHEN operator = '>=' AND TRY_CONVERT(FLOAT,effectiveCompareValue) >= TRY_CONVERT(FLOAT,value) THEN 1
            WHEN operator = '<' AND TRY_CONVERT(FLOAT,effectiveCompareValue) < TRY_CONVERT(FLOAT,value) THEN 1
            WHEN operator = '<=' AND TRY_CONVERT(FLOAT,effectiveCompareValue) <= TRY_CONVERT(FLOAT,value) THEN 1
            WHEN operator = 'IS NULL' AND effectiveCompareValue IS NULL THEN 1
            WHEN operator = 'IS NOT NULL' AND effectiveCompareValue IS NOT NULL THEN 1

            ELSE 0
        END AS conditionMatch
    FROM allValues
),

--------------------------------------------------------
-- 6. AND/OR pro Label
--------------------------------------------------------
labelMatches AS (
    SELECT processValueId, columnLabel, logic,
        COUNT(jsonKey) AS totalConditions,
        SUM(conditionMatch) AS matchedConditions,
        CASE
            WHEN COUNT(jsonKey)=0 THEN 1                          -- kein Filter → Match
            WHEN logic='AND' AND SUM(conditionMatch)=COUNT(jsonKey) THEN 1
            WHEN logic='OR' AND SUM(conditionMatch)>0 THEN 1
            ELSE 0
        END AS labelMatched
    FROM evaluatedConditions
    GROUP BY processValueId, columnLabel, logic
),

--------------------------------------------------------
-- 7. Multi-Label AND pro Patient
--------------------------------------------------------
patientMatches AS (
    SELECT processValueId,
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
-- 9. Aggregation für Pivot
--------------------------------------------------------
aggregatedFieldValues AS (
    SELECT
        av.processValueId,
        MAX(av.processId) AS processId,
        MAX(av.createdBy) AS createdBy,
        MAX(av.patientId) AS patientId,
        MAX(av.primary_hospital_id) AS primary_hospital_id,
        MAX(av.first_name) AS first_name,
        MAX(av.last_name) AS last_name,
        MAX(av.date_of_birth) AS date_of_birth,
        MAX(av.sex) AS sex,
        av.columnLabel,
        CASE WHEN COUNT(*) = 1 THEN MAX(av.fieldJson) ELSE '[' + STRING_AGG(av.fieldJson, ',') + ']' END AS aggregated_value
    FROM (
        SELECT DISTINCT processValueId, columnLabel, fieldJson,
            processId, createdBy, patientId, primary_hospital_id,
            first_name, last_name, date_of_birth, sex
        FROM allValues
        WHERE processValueId IN (SELECT processValueId FROM filteredPatients)
    ) av
    GROUP BY av.processValueId, av.columnLabel
)

--------------------------------------------------------
-- 10. Pivot
--------------------------------------------------------
SELECT (
    SELECT *
    FROM aggregatedFieldValues
    PIVOT (
        MAX(aggregated_value)
        FOR columnLabel IN (
            {}
        )
    ) AS final
    WHERE
        createdBy IN ({})
        {{ordering}}
        {{rowlimitation}}
	FOR JSON PATH
) AS resultJson
