WITH formIdByFormValueIdResultData AS (
SELECT DISTINCT
	fv.form_id AS formId
FROM form_values fv
WHERE
	fv.id = @p1
	AND fv.active = 1
)
SELECT DISTINCT formId FROM formIdByFormValueIdResultData