CREATE VIEW dbo.ProcessValueView AS
	WITH processValueIds AS (
	SELECT DISTINCT
		processLabelView.*
		,fv.id as formValueId
		,bv.value as boolValue
		,dtv.start as datetimeValue
		,tv.value as textValue
		,nv.value as numberValue
		,pvEnumValues.enumValue as enumValue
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
	LEFT JOIN number_values nv ON
		nv.form_value_id = fv.id
		AND nv.field_id = processLabelView.fieldId
		AND nv.active = 1
	LEFT JOIN ProcessValueViewForEnums pvEnumValues ON
		pvEnumValues.process_value_id = processLabelView.process_value_id
		AND pvEnumValues.formPos = processLabelView.formPos
		AND pvEnumValues.formId = processLabelView.formId
		AND pvEnumValues.fieldPos = processLabelView.fieldPos
		AND pvEnumValues.fieldId = processLabelView.fieldId
		AND pvEnumValues.fieldLabel = processLabelView.fieldLabel
		AND pvEnumValues.enumValue IS NOT NULL
	)
	SELECT DISTINCT * FROM processValueIds
	