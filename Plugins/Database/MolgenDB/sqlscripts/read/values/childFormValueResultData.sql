WITH childFormValueResultData AS (
	SELECT DISTINCT
		ffv.fieldId,
		ffv.formId,
		ffv.formValueId,
		ffv.childFormValueId
	FROM FieldOptionChildFormView ffv
	INNER JOIN form_values fv ON
		fv.form_id = ffv.formId
		OR fv.id = ffv.formValueId
		OR fv.id = ffv.childFormValueId 
	INNER JOIN process_values pv ON
		pv.id = fv.process_value_id
		AND pv.patient_id = fv.patient_id
	WHERE
		fv.form_id = @p1
		AND fv.patient_id = @p2
		AND fv.process_value_id = @p3
		AND ffv.formValueId = @p4
		AND ffv.active = 1
		AND fv.active = 1
		AND pv.active = 1
)
SELECT DISTINCT * FROM childFormValueResultData