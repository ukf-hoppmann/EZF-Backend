WITH initialCreatedAtResultData AS (
    SELECT
        pv.created_at AS initialCreatedAt
    FROM process_values pv
    WHERE 
        pv.id = @p1
        AND pv.active = 1
)

SELECT DISTINCT * FROM initialCreatedAtResultData;