CREATE OR ALTER VIEW dbo.ProcessValueViewForEnums AS
	WITH enumValueIds AS (
	SELECT DISTINCT
		pv.id AS process_value_id
		,procfrms.form_position AS formPos
		,procfrms.form_id AS formId
		,frmfields.field_position AS fieldPos
		,frmfields.field_id AS fieldId
		,flds.field_label AS fieldLabel
		,eo.enum_option as enumValue
	FROM process_forms procfrms
	INNER JOIN process_values pv ON
		pv.process_id = procfrms.process_id
		AND pv.active = 1
		AND procfrms.active = 1
	INNER JOIN forms frms ON 
		frms.id = procfrms.form_id
		AND frms.active = 1
	INNER JOIN fields flds ON
		flds.active = 1
	INNER JOIN form_fields frmfields ON
		frmfields.form_id = procfrms.form_id
		AND flds.id = frmfields.field_id
		AND frmfields.active = 1
	LEFT JOIN form_values fv ON
		fv.process_value_id = pv.id
		AND fv.form_id = procfrms.form_id
		AND fv.patient_id = pv.patient_id
		AND fv.active = 1
	INNER JOIN enum_options eo ON
		eo.field_id = frmfields.field_id
		AND eo.enum_option IS NOT NULL
		AND eo.active = 1
	INNER JOIN enum_values ev ON
		ev.form_value_id = fv.id
		AND ev.enum_id = eo.id
		AND ev.active = 1
	)
	SELECT DISTINCT * FROM enumValueIds;