WITH fieldIdResultData AS (
SELECT DISTINCT
	fff.field_id AS fieldId
FROM form_form_fields fff
WHERE
	fff.form_id = @p1
 	AND fff.active = 1
)
SELECT DISTINCT fieldId FROM fieldIdResultData