
CREATE VIEW dbo.ProcessLabelView AS
	WITH processValueIds AS (
	SELECT
		processvalues.created_by AS created_by
		,processvalues.process_id AS process_id
		,processvalues.id as process_value_id
		,pat.id as patientId
		,pat.primary_hospital_id AS piz
		,pat.first_name as firstname
		,pat.last_name as lastname
		,pat.date_of_birth
		,pat.sex
		,procfrms.form_position as formPos
		,frmfields.form_id as formId
		,frms.form_label as formLabel
		,frmfields.field_id as fieldId
		,flds.field_name as fieldName
		,flds.field_abbreviation as fieldAbbreviation
		,flds.field_label as fieldLabel
		,flds.field_type as fieldType
		,frmfields.field_mandatory as fieldMandatory
		,frmfields.field_position as fieldPos
		,flds.active as fieldActive
	FROM process_values processvalues
	INNER JOIN patients pat ON 
		pat.id = processvalues.patient_id
	INNER JOIN process_forms procfrms ON 
		procfrms.process_id = processvalues.process_id
		AND procfrms.active = 1
		AND processvalues.active = 1
	INNER JOIN forms frms ON 
		frms.id = procfrms.form_id
		AND frms.active = 1
	INNER JOIN fields flds ON
		flds.active = 1
	INNER JOIN form_fields frmfields ON
		frmfields.form_id = procfrms.form_id
		AND flds.id = frmfields.field_id
	WHERE
		processvalues.active = 1
	)
    SELECT DISTINCT * FROM processValueIds
	ORDER BY process_value_id, formPos, fieldPos
    
	
