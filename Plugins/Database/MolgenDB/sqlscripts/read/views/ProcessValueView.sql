CREATE VIEW dbo.ProcessValueView AS
	WITH processValueIds AS (
	SELECT
		processLabelView.*
		,bv.value as boolValue
		,dtv.start as datetimeValue
		,tv.value as textValue
		,eo.field_id as enumFieldId
		,eo.enum_option as enumValue
		,ev.enum_id as enumValueId
	FROM ProcessLabelView processLabelView
	LEFT JOIN form_values fv ON
		fv.process_value_id = processLabelView.process_value_id
		AND fv.form_id = processLabelView.formId
		AND fv.patient_id = processLabelView.patientId
		AND fv.active = 1
	LEFT JOIN boolean_values bv ON
		bv.form_value_id = fv.id
		AND bv.field_id = processLabelView.fieldId
		AND bv.active = 1
	LEFT JOIN datetime_values dtv ON
		dtv.form_value_id = fv.id
		AND dtv.field_id = processLabelView.fieldId
		AND dtv.active = 1
	LEFT JOIN text_values tv ON
		tv.form_value_id = fv.id
		AND tv.field_id = processLabelView.fieldId
		AND tv.active = 1
	LEFT JOIN enum_options eo ON
		eo.field_id = processLabelView.fieldId
		AND eo.active = 1
	LEFT JOIN enum_values ev ON
		ev.form_value_id = fv.id
		AND ev.enum_id = eo.id
		AND ev.active = 1
	)
	SELECT DISTINCT * FROM processValueIds
	