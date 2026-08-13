WITH formIdResultData AS (
SELECT DISTINCT
	fff.form_id AS formId
FROM form_form_fields fff
WHERE
	fff.field_id = @p1
 	AND fff.active = 1
)
SELECT DISTINCT formId FROM formIdResultData