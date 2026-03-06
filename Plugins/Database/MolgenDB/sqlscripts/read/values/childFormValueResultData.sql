WITH childFormValueResultData AS (
	SELECT DISTINCT
		childFormId AS id,
		childFormValueId AS formValueId
	FROM FieldOptionChildFormView childForms
	INNER JOIN form_values fv ON
		fv.form_id = childForms.childFormId
	INNER JOIN process_values pv ON
		pv.id = fv.process_value_id
	WHERE
		childForms.fieldId = @p1
		AND fv.patient_id = @p2
		AND fv.process_value_id = @p3
		AND fv.active = 1
		AND pv.active = 1
)
SELECT DISTINCT * FROM childFormValueResultData