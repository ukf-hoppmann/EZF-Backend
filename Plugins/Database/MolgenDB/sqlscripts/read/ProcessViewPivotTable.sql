DECLARE @processId UNIQUEIDENTIFIER = {};
DECLARE @filterJson NVARCHAR(MAX) = N'[{{filterconditions}}]';

--------------------------------------------------------
-- 1. JSON-Filter in temporäre Tabelle parsen
--------------------------------------------------------
DECLARE @FilterConditions TABLE (
    columnLabel NVARCHAR(100),
    logic NVARCHAR(10),
    jsonKey NVARCHAR(100),
    operator NVARCHAR(20),
    rawValue NVARCHAR(200),
    valueDate DATE,
    valueNumber FLOAT
);

INSERT INTO @FilterConditions(columnLabel, logic, jsonKey, operator, rawValue, valueDate, valueNumber)
SELECT
    JSON_VALUE(f.value,'$.columnLabel') AS columnLabel,
    ISNULL(JSON_VALUE(f.value,'$.logic'),'AND') AS logic,
    JSON_VALUE(c.value,'$.jsonKey') AS jsonKey,
    JSON_VALUE(c.value,'$.operator') AS operator,
    JSON_VALUE(c.value,'$.value') AS rawValue,
    TRY_CONVERT(DATE, JSON_VALUE(c.value,'$.value')) AS valueDate,
    TRY_CONVERT(FLOAT, JSON_VALUE(c.value,'$.value')) AS valueNumber
FROM OPENJSON(ISNULL(@filterJson,'[]')) f
CROSS APPLY OPENJSON(f.value,'$.conditions') c;

--------------------------------------------------------
-- 2. Basiswerte vorberechnen inkl. JSON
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
        flds.field_type AS fieldType,
        CAST(dtv.start AS DATE) AS dateCompareValue,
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
                fov.formValueId AS parentFormValueId,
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
    JOIN form_fields ff ON ff.form_id = pf.form_id AND ff.active = 1
    JOIN fields flds ON flds.id = ff.field_id AND flds.active = 1
    LEFT JOIN FieldOptionChildFormView fov ON fov.formId = ff.form_id AND fov.active = 1
    LEFT JOIN ProcessValueViewForEnums ev ON ev.process_value_id = pv.id AND ev.fieldId = flds.id

	OUTER APPLY (
		SELECT TOP (1) fv.*
		FROM form_values fv
		WHERE
            fv.process_value_id = pv.id
            AND fv.form_id = pf.form_id
            AND fv.patient_id = pv.patient_id
            AND fv.active = 1	        
			AND (
				-- 1) form_value kommt überhaupt nicht in form_form_values vor
				NOT EXISTS (
					SELECT 1
					FROM form_form_values ffv
					WHERE ffv.form_value_id = fv.id
					OR ffv.child_form_value_id = fv.id
				)
				-- 2) form_value ist Root (Parent, aber kein Child)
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
		ORDER BY fv.id  -- deterministisch; bei Bedarf ändern
	) AS fv

    -- CROSS APPLY (
    --     SELECT TOP (1) fv.*
    --     FROM form_values fv
    --     WHERE
    --         fv.process_value_id = pv.id
    --         AND fv.form_id = pf.form_id
    --         AND fv.patient_id = pv.patient_id
    --         AND fv.active = 1	        
    --         AND NOT EXISTS (
    --             SELECT 1
    --             FROM form_form_values ffv
    --             WHERE ffv.child_form_value_id = fv.id
    --         )
    --     ORDER BY fv.id
    -- ) AS fv
    
    LEFT JOIN text_values tv ON tv.form_value_id = fv.id AND tv.field_id = flds.id AND tv.active = 1
    LEFT JOIN number_values nv ON nv.form_value_id = fv.id AND nv.field_id = flds.id AND nv.active = 1
    LEFT JOIN boolean_values bv ON bv.form_value_id = fv.id AND bv.field_id = flds.id AND bv.active = 1
    LEFT JOIN datetime_values dtv ON dtv.form_value_id = fv.id AND dtv.field_id = flds.id AND dtv.active = 1
    WHERE pv.active = 1
      AND pv.process_id = @processId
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
        'STATIC' AS columnLabel,
        NULL AS compareValue,
        NULL AS fieldType,
        NULL AS dateCompareValue,
        (
            SELECT
                first_name,
                last_name,
                primary_hospital_id,
                sex,
                CONVERT(VARCHAR(10), date_of_birth, 120) AS date_of_birth
            FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
        ) AS fieldJson
    FROM baseValues
    GROUP BY processId, createdBy, processValueId, patientId, primary_hospital_id, first_name, last_name, date_of_birth, sex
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
    LEFT JOIN @FilterConditions fc ON v.columnLabel = fc.columnLabel
),

--------------------------------------------------------
-- 5. Bedingungen auswerten
--------------------------------------------------------
evaluatedConditions AS (
    SELECT *,
        CASE
            WHEN jsonKey IS NULL THEN 1

            -- DATE
            WHEN cmpDate IS NOT NULL AND valueDate IS NOT NULL THEN
                CASE operator
                    WHEN '='  THEN IIF(cmpDate = valueDate, 1, 0)
                    WHEN '!=' THEN IIF(cmpDate <> valueDate, 1, 0)
                    WHEN '>'  THEN IIF(cmpDate > valueDate, 1, 0)
                    WHEN '>=' THEN IIF(cmpDate >= valueDate, 1, 0)
                    WHEN '<'  THEN IIF(cmpDate < valueDate, 1, 0)
                    WHEN '<=' THEN IIF(cmpDate <= valueDate, 1, 0)
                END

            -- STRING
            WHEN operator = 'LIKE'     THEN IIF(cmpValue COLLATE DATABASE_DEFAULT LIKE rawValue, 1, 0)
            WHEN operator = 'NOT LIKE' THEN IIF(cmpValue COLLATE DATABASE_DEFAULT NOT LIKE rawValue, 1, 0)
            WHEN operator = '='        THEN IIF(cmpValue COLLATE DATABASE_DEFAULT = rawValue, 1, 0)
            WHEN operator = '!='       THEN IIF(cmpValue COLLATE DATABASE_DEFAULT <> rawValue, 1, 0)

            -- NUMBER
            WHEN valueNumber IS NOT NULL THEN
                CASE operator
                    WHEN '>'  THEN IIF(TRY_CONVERT(FLOAT, cmpValue) > valueNumber, 1, 0)
                    WHEN '>=' THEN IIF(TRY_CONVERT(FLOAT, cmpValue) >= valueNumber, 1, 0)
                    WHEN '<'  THEN IIF(TRY_CONVERT(FLOAT, cmpValue) < valueNumber, 1, 0)
                    WHEN '<=' THEN IIF(TRY_CONVERT(FLOAT, cmpValue) <= valueNumber, 1, 0)
                END

            WHEN operator = 'IS NULL'     THEN IIF(cmpValue COLLATE DATABASE_DEFAULT IS NULL, 1, 0)
            WHEN operator = 'IS NOT NULL' THEN IIF(cmpValue COLLATE DATABASE_DEFAULT IS NOT NULL, 1, 0)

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
            WHEN logic = 'OR' AND SUM(conditionMatch) > 0 THEN 1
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
        CASE WHEN COUNT(*) = 1 THEN MAX(av.fieldJson)
             ELSE '[' + STRING_AGG(av.fieldJson, ',') + ']' END AS aggregated_value
    FROM (
        SELECT DISTINCT
            processValueId,
            columnLabel,
            fieldJson,
            processId,
            createdBy,
            patientId,
            primary_hospital_id,
            first_name,
            last_name,
            date_of_birth,
            sex
        FROM allValues
        WHERE processValueId IN (SELECT processValueId FROM filteredPatients)
    ) av
    GROUP BY av.processValueId, av.columnLabel
)

--------------------------------------------------------
-- 10. Pivot (statisch, keine dynamischen Spalten)
--------------------------------------------------------
SELECT (
    SELECT *
    FROM aggregatedFieldValues
    PIVOT (
        MAX(aggregated_value)
        FOR columnLabel IN (
            [STATIC], {}
        )
    ) AS final
    WHERE createdBy IN ({})
    {{ordering}}
    {{rowlimitation}}
    FOR JSON PATH
) AS resultJson;
