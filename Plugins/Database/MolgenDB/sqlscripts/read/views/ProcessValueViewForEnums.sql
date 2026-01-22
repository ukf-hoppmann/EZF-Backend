CREATE VIEW dbo.ProcessValueViewForEnums AS
	WITH processValueIds AS (
	SELECT DISTINCT
		processLabelView.process_value_id
		,processLabelView.formPos
		,processLabelView.formId
		,processLabelView.fieldPos
		,processLabelView.fieldId
		,processLabelView.fieldLabel
		,eo.enum_option as enumValue
	FROM ProcessLabelView processLabelView
	LEFT JOIN form_values fv ON
		fv.process_value_id = processLabelView.process_value_id
		AND fv.form_id = processLabelView.formId
		AND fv.patient_id = processLabelView.patientId
		AND fv.active = 1
	INNER JOIN enum_options eo ON
		eo.field_id = processLabelView.fieldId
		AND eo.enum_option IS NOT NULL
		AND eo.active = 1
	INNER JOIN enum_values ev ON
		ev.form_value_id = fv.id
		AND ev.enum_id = eo.id
		AND ev.active = 1
	)
	SELECT DISTINCT * FROM processValueIds