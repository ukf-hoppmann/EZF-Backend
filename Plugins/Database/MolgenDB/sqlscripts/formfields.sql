WITH fieldListResultData AS (
SELECT DISTINCT
	flds.id AS id
	,frm_values.patient_id AS pat_id
	,flds.field_name AS field_name
	,flds.field_type AS field_type
	,form_flds.field_mandatory AS field_manatory
	,form_flds.field_position AS field_order
FROM form_fields form_flds
INNER JOIN forms frms ON
	frms.id = form_flds.form_id
INNER JOIN fields flds ON 
	flds.id = form_flds.field_id
LEFT JOIN form_values frm_values ON 
	frm_values.form_id = form_flds.form_id
WHERE
	form_flds.form_id = @P1
)
SELECT * FROM fieldListResultData
ORDER BY fieldListResultData.field_order ASC