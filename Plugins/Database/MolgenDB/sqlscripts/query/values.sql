WITH formValuenResultData AS (
SELECT DISTINCT
	formvalues.id AS id
	,ev.enum_id AS enum_id
	,bv.value AS bool_value
	,dtv.[start] AS dtstart
	,dtv.[end] AS dtend
	,nv.value AS [value]
	,tv.value AS text_value
FROM form_values formvalues
INNER JOIN form_fields fields ON
	fields.form_id = formvalues.form_id 
INNER JOIN patient_identifiers patidentifiers ON
	patidentifiers.patient_id = formvalues.patient_id
LEFT JOIN enum_values ev ON 
	ev.form_value_id = formvalues.id
LEFT JOIN boolean_values bv ON 
	bv.form_value_id = formvalues.id
LEFT JOIN datetime_values dtv ON 
	dtv.form_value_id = formvalues.id
LEFT JOIN number_values nv ON 
	nv.form_value_id = formvalues.id
LEFT JOIN text_values tv ON 
	tv.form_value_id = formvalues.id
WHERE
	fields.id = @p1
	AND formvalues.form_id = @p2
	AND formvalues.process_id = @p3
)
SELECT * FROM formValuenResultData