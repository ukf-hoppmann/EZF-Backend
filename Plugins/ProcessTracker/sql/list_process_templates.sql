WITH ranked_processes AS (
    SELECT
        id,
        process_name,
        active,
        changed_at,
        ROW_NUMBER() OVER (
            PARTITION BY process_name
            ORDER BY changed_at DESC
        ) AS version_rank
    FROM processes
    WHERE NULLIF(LTRIM(RTRIM(CONVERT(varchar(36), created_by))), '') IS NOT NULL
)
SELECT
    id AS process_id,
    process_name,
    active
FROM ranked_processes
WHERE
    (@p1 = 0 AND active = 1)
    OR
    (@p1 = 1 AND version_rank = 1);
