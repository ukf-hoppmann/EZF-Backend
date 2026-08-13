WITH initialCreatedAtResultData AS (
    SELECT
        fv.created_at AS initialCreatedAt
    FROM form_values fv
    WHERE 
        fv.id = @p1
        AND fv.active = 1
)

SELECT DISTINCT * FROM initialCreatedAtResultData;