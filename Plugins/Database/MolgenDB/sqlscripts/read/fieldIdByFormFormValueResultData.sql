WITH fieldIdResultData AS (
SELECT DISTINCT
	ffv.field_id AS fieldId
FROM form_form_values ffv
WHERE
	ffv.form_value_id = @p1
    AND ffv.child_form_value_id = @p2
	AND ffv.active = 1
)
SELECT DISTINCT fieldId FROM fieldIdResultData