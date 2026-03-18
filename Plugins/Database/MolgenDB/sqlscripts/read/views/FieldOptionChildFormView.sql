CREATE OR ALTER VIEW dbo.FieldOptionChildFormView AS
	WITH fieldOptionValues AS (
		SELECT
			flds.id AS fieldId,
			frms.id AS formId,
			frms.form_name AS formName,
			ffv.form_value_id AS formValueId,
			ffv.child_form_value_id AS childFormValueId,
			ffv.active AS active
		FROM form_form_values ffv
		INNER JOIN form_values fv ON
			fv.id = ffv.child_form_value_id
			AND fv.active = 1
		INNER JOIN process_values pv ON
			pv.id = fv.process_value_id
			AND pv.active = 1
		INNER JOIN patients pat ON
			pat.id = fv.patient_id
		INNER JOIN forms frms ON 
			frms.id = fv.form_id
            AND frms.active = 1
		INNER JOIN fields flds ON 
			flds.id = ffv.field_id
            AND flds.active = 1
	)
	SELECT DISTINCT * FROM fieldOptionValues
