WITH formValueIdResultData AS (
SELECT DISTINCT
	formvalues.id AS id
FROM form_values formvalues
WHERE
	formvalues.patient_id = @p1
	AND formvalues.process_value_id = @p2
	AND formvalues.form_id = @p3
    AND formvalues.active = 1
)
SELECT DISTINCT id FROM formValueIdResultData