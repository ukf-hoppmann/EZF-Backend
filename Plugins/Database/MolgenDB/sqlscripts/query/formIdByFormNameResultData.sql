WITH formIdByFormNameResultData AS (
SELECT DISTINCT
	frms.id AS id
FROM forms frms
WHERE
	frms.form_name = @p1
    AND frms.created_by = @p2
    AND frms.active = 1
)
SELECT DISTINCT id FROM formIdByFormNameResultData