WITH formValueIdResultData AS (
	SELECT DISTINCT
		ffv.child_form_value_id AS id,
		ffv.created_at AS createdAt,
		ffv.changed_at AS changedAt,
		ffv.created_by AS createdBy
	FROM form_form_values ffv
	INNER JOIN form_values fv ON
		fv.id = ffv.child_form_value_id
	INNER JOIN patients pat ON
		pat.id = fv.patient_id
	WHERE
		fv.form_id = @p1
		AND ffv.active = 1
		AND fv.active = 1
)
SELECT DISTINCT * FROM formValueIdResultData