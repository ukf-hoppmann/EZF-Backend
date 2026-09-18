SELECT DISTINCT
    p.id AS process_id,
    p.process_name,
    pv.id AS process_value_id,
    pv.current_step,
    pv.active,
    pv.created_at AS initial_created_at
FROM process_values pv
INNER JOIN processes p ON p.id = pv.process_id
WHERE
    pv.patient_id = @p1
    AND pv.active = 1
    AND NULLIF(LTRIM(RTRIM(CONVERT(varchar(36), p.created_by))), '') IS NOT NULL;
