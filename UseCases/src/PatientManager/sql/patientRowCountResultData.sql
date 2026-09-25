DECLARE @filterJson NVARCHAR(MAX) = N'[{{filterconditions}}]';

--------------------------------------------------------
-- 1. Filter parsen
--------------------------------------------------------
WITH filterConditions AS (
    SELECT
        JSON_VALUE(f.value,'$.columnLabel') AS columnLabel,
        ISNULL(JSON_VALUE(f.value,'$.logic'),'AND') AS logic,
        JSON_VALUE(c.value,'$.jsonKey') AS jsonKey,
        JSON_VALUE(c.value,'$.operator') AS operator,
        JSON_VALUE(c.value,'$.value') AS rawValue,
        TRY_CONVERT(DATE, JSON_VALUE(c.value,'$.value')) AS valueDate,
        TRY_CONVERT(FLOAT, JSON_VALUE(c.value,'$.value')) AS valueNumber
    FROM OPENJSON(ISNULL(@filterJson,'[]')) f
    CROSS APPLY OPENJSON(f.value,'$.conditions') c
),

--------------------------------------------------------
-- 2. Nur Patienten (STATIC)
--------------------------------------------------------
baseValues AS (
    SELECT
        pat.created_by AS createdBy,
        pat.id AS patientId,
        pat.primary_hospital_id,
        pat.first_name,
        pat.last_name,
        pat.date_of_birth,
        pat.sex,
        'STATIC' AS columnLabel
    FROM patients pat
),

--------------------------------------------------------
-- 3. Vergleichswerte bauen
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
            WHEN fc.jsonKey = 'date_of_birth'
                THEN CAST(v.date_of_birth AS DATE)
        END AS cmpDate,

        CASE fc.jsonKey
            WHEN 'first_name' THEN v.first_name
            WHEN 'last_name' THEN v.last_name
            WHEN 'sex' THEN v.sex
            WHEN 'primary_hospital_id' THEN CAST(v.primary_hospital_id AS NVARCHAR(50))
            WHEN 'date_of_birth' THEN CONVERT(NVARCHAR(10), v.date_of_birth, 120)
        END AS cmpValue

    FROM baseValues v
    LEFT JOIN filterConditions fc
        ON fc.columnLabel = 'STATIC'
),

--------------------------------------------------------
-- 4. Bedingungen evaluieren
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
            WHEN operator = 'LIKE'     THEN IIF(cmpValue LIKE rawValue, 1, 0)
            WHEN operator = 'NOT LIKE' THEN IIF(cmpValue NOT LIKE rawValue, 1, 0)
            WHEN operator = '='        THEN IIF(cmpValue = rawValue, 1, 0)
            WHEN operator = '!='       THEN IIF(cmpValue <> rawValue, 1, 0)

            -- NUMBER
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
-- 5. Label-Auswertung (nur STATIC!)
--------------------------------------------------------
labelMatches AS (
    SELECT
        patientId,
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
    GROUP BY patientId, logic
),

--------------------------------------------------------
-- 6. Patient Match
--------------------------------------------------------
patientMatches AS (
    SELECT
        patientId,
        CASE WHEN SUM(labelMatched) = COUNT(*) THEN 1 ELSE 0 END AS patientMatched
    FROM labelMatches
    GROUP BY patientId
)

--------------------------------------------------------
-- 7. COUNT
--------------------------------------------------------
SELECT COUNT(*) AS totalCount
FROM patientMatches pm
JOIN patients pat ON pat.id = pm.patientId
WHERE pm.patientMatched = 1
  AND pat.created_by IN ({});
