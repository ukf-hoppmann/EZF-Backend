	WITH processFieldsByFormsResultData AS (
	SELECT
		frms.id AS form_id
		,frms.form_name AS form_name
		,frms.form_label AS form_label
		,procforms.form_position AS form_position
		,frms.active  AS active
		,frmfields.field_id AS field_id 
		,flds.field_name AS field_name
		,flds.field_abbreviation AS field_abbreviation
		,flds.field_label AS field_label
		,flds.field_type AS field_type
		,frmfields.field_mandatory AS field_mandatory
		,frmfields.field_position AS field_order
		,flds.active AS fieldactive
	FROM forms frms
	INNER JOIN process_forms procforms ON 
		procforms.process_id = @p1
		AND frms.id = procforms.form_id
	INNER JOIN form_fields frmfields ON 
		frmfields.form_id = frms.id
	INNER JOIN fields flds ON 
		flds.id = frmfields.field_id
	WHERE
		frms.active = 1
	)
    SELECT DISTINCT * FROM processFieldsByFormsResultData
    ORDER BY form_position