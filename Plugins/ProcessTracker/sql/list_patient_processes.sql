-- Keep one representative process_value per patient/process: prefer an active row;
-- only when none exists, return the newest inactive row for UI status rendering.
WITH RankedProcessValues AS (
    SELECT
        pv.id,
        pv.process_id,
        pv.patient_id,
        pv.current_step,
        pv.active,
        pv.created_at,
        ROW_NUMBER() OVER (
            PARTITION BY pv.patient_id, pv.process_id
            ORDER BY
                CASE WHEN pv.active = 1 THEN 0 ELSE 1 END,
                pv.created_at DESC,
                pv.id DESC
        ) AS selection_rank
    FROM process_values AS pv
    WHERE pv.patient_id = @p1
)
SELECT DISTINCT
    p.id AS process_id,
    p.process_name,
    pv.id AS process_value_id,
    pv.current_step,
    pv.active,
    pv.created_at AS initial_created_at
FROM RankedProcessValues AS pv
INNER JOIN processes AS p ON p.id = pv.process_id
WHERE
    pv.selection_rank = 1
    AND NULLIF(LTRIM(RTRIM(CONVERT(varchar(36), p.created_by))), '') IS NOT NULL;
