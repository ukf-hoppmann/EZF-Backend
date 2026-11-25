DECLARE @filterJson NVARCHAR(MAX) = @p1;

--------------------------------------------------------
-- 1. JSON Filter
--
-- Each array entry represents one patient-column group.
-- `logic` is the conjunction INSIDE the group (from the
-- expression), while `joinLogic` is the conjunction BETWEEN
-- this group and the preceding group (from filtering.conjunctions).
--------------------------------------------------------
DECLARE @FilterConditions TABLE (
    groupIndex INT,
    columnLabel NVARCHAR(100),
    logic NVARCHAR(10),
    joinLogic NVARCHAR(10),
    jsonKey NVARCHAR(100),
    operator NVARCHAR(20),
    rawValue NVARCHAR(200),
    valueDate DATE,
    valueNumber FLOAT
);

INSERT INTO @FilterConditions
SELECT
    TRY_CONVERT(INT, f.[key]),
    JSON_VALUE(f.value,'$.columnLabel'),
    ISNULL(JSON_VALUE(f.value,'$.logic'),'AND'),
    JSON_VALUE(f.value,'$.joinLogic'),
    JSON_VALUE(c.value,'$.jsonKey'),
    JSON_VALUE(c.value,'$.operator'),
    JSON_VALUE(c.value,'$.value'),
    TRY_CONVERT(DATE, JSON_VALUE(c.value,'$.value')),
    TRY_CONVERT(FLOAT, JSON_VALUE(c.value,'$.value'))
FROM OPENJSON(ISNULL(@filterJson,'[]')) f
CROSS APPLY OPENJSON(f.value,'$.conditions') c;

--------------------------------------------------------
-- 2. Nur Patienten (STATIC)
--------------------------------------------------------
WITH baseValues AS (
    SELECT
        pat.created_by AS createdBy,
        pat.id AS patientId,
        pat.primary_hospital_id,
        pat.first_name,
        pat.last_name,
        pat.date_of_birth,
        pat.sex,
        'STATIC' AS columnLabel,

        (
            SELECT
                pat.first_name,
                pat.last_name,
                pat.primary_hospital_id,
                pat.sex,
                CONVERT(VARCHAR(10), pat.date_of_birth, 120) AS date_of_birth
            FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
        ) AS fieldJson
    FROM patients pat
),

--------------------------------------------------------
-- 3. Vergleichswerte
--------------------------------------------------------
allValues AS (
    SELECT
        v.*,
        fc.groupIndex,
        fc.joinLogic,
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
    LEFT JOIN @FilterConditions fc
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

            -- NUMBER (kept for SQL contract compatibility; NAME filters currently compile only supported static patient columns)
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
-- 5. Match je Patient und Spaltengruppe
--------------------------------------------------------
groupMatches AS (
    SELECT
        patientId,
        groupIndex,
        MAX(joinLogic) AS joinLogic,
        CASE
            WHEN ISNULL(MAX(logic), 'AND') = 'OR' AND SUM(conditionMatch) > 0 THEN 1
            WHEN ISNULL(MAX(logic), 'AND') = 'AND' AND SUM(conditionMatch) = COUNT(*) THEN 1
            WHEN COUNT(*) = 0 THEN 1
            ELSE 0
        END AS groupMatched
    FROM evaluatedConditions
    WHERE groupIndex IS NOT NULL
    GROUP BY patientId, groupIndex
),

--------------------------------------------------------
-- 6. Gruppen mit SQL-AND/OR-Vorrang aus joinLogic verbinden
--------------------------------------------------------
filterEvaluation AS (
    SELECT
        patientId,
        groupIndex,
        CAST(groupMatched AS INT) AS andChainMatched,
        CAST(0 AS INT) AS orChainMatched
    FROM groupMatches
    WHERE groupIndex = 0

    UNION ALL

    SELECT
        nextGroup.patientId,
        nextGroup.groupIndex,
        CASE
            WHEN UPPER(ISNULL(nextGroup.joinLogic, 'AND')) = 'OR'
                THEN CAST(nextGroup.groupMatched AS INT)
            ELSE
                CASE
                    WHEN previous.andChainMatched = 1 AND nextGroup.groupMatched = 1 THEN 1
                    ELSE 0
                END
        END AS andChainMatched,
        CASE
            WHEN UPPER(ISNULL(nextGroup.joinLogic, 'AND')) = 'OR'
                THEN CASE
                    WHEN previous.orChainMatched = 1 OR previous.andChainMatched = 1 THEN 1
                    ELSE 0
                END
            ELSE
                previous.orChainMatched
        END AS orChainMatched
    FROM filterEvaluation previous
    INNER JOIN groupMatches nextGroup
        ON nextGroup.patientId = previous.patientId
       AND nextGroup.groupIndex = previous.groupIndex + 1
),

--------------------------------------------------------
-- 7. Patienten, die den gesamten Filter erfüllen
--------------------------------------------------------
filteredPatients AS (
    SELECT b.patientId
    FROM baseValues b
    WHERE NOT EXISTS (SELECT 1 FROM @FilterConditions)
       OR EXISTS (
            SELECT 1
            FROM filterEvaluation finalEvaluation
            WHERE finalEvaluation.patientId = b.patientId
              AND (finalEvaluation.andChainMatched = 1 OR finalEvaluation.orChainMatched = 1)
              AND NOT EXISTS (
                    SELECT 1
                    FROM groupMatches laterGroup
                    WHERE laterGroup.patientId = finalEvaluation.patientId
                      AND laterGroup.groupIndex = finalEvaluation.groupIndex + 1
              )
       )
),

--------------------------------------------------------
-- 8. Aggregation (nur STATIC)
--------------------------------------------------------
aggregatedFieldValues AS (
    SELECT
        patientId AS Id,
        MAX(createdBy) AS createdBy,
        MAX(primary_hospital_id) AS primary_hospital_id,
        MAX(first_name) AS first_name,
        MAX(last_name) AS last_name,
        MAX(date_of_birth) AS date_of_birth,
        MAX(sex) AS sex,
        'STATIC' AS columnLabel,
        MAX(fieldJson) AS aggregated_value
    FROM baseValues
    WHERE patientId IN (SELECT patientId FROM filteredPatients)
    GROUP BY patientId
)

--------------------------------------------------------
-- 9. Pivot
--------------------------------------------------------
SELECT *
FROM aggregatedFieldValues
PIVOT (
    MAX(aggregated_value)
    FOR columnLabel IN ([STATIC])
) AS final
WHERE createdBy IN (SELECT DISTINCT id FROM users)
{{ordering}}
{{rowlimitation}}
OPTION (MAXRECURSION 0)
