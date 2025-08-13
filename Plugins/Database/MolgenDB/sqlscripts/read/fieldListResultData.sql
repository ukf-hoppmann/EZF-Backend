WITH fieldListResultData AS (
SELECT DISTINCT
	flds.id AS id
	,flds.field_name AS field_name
	,flds.field_label AS field_label
	,flds.field_type AS field_type
	,form_flds.field_mandatory AS field_manatory
	,form_flds.field_position AS field_order
	,flds.active AS active
FROM form_fields form_flds
INNER JOIN forms frms ON
	frms.id = form_flds.form_id
INNER JOIN fields flds ON 
	flds.id = form_flds.field_id
WHERE
	form_flds.form_id = @p1
	AND flds.active = 1
)
SELECT * FROM fieldListResultData
ORDER BY fieldListResultData.field_order ASC