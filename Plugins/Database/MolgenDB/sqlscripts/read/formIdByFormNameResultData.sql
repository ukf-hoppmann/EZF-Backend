WITH formIdResultData AS (
SELECT DISTINCT
	frms.id AS formId
FROM forms frms
WHERE
	frms.form_name = @p1
	AND frms.active = 1
)
SELECT DISTINCT formId FROM formIdResultData