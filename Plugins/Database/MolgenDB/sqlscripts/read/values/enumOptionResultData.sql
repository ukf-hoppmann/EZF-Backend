WITH enumOptionResultData AS (
SELECT DISTINCT
	enumoptions.id AS id
	,enumoptions.enum_option AS [option]
	,ev.form_value_id AS formValueId
FROM enum_options enumoptions
INNER JOIN enum_values ev ON
	ev.enum_id = enumoptions.id
INNER JOIN form_values fv ON
	fv.id = ev.form_value_id
INNER JOIN form_fields fields ON
	fields.form_id = fv.form_id
INNER JOIN process_values pv ON
	pv.id = fv.process_value_id
INNER JOIN processes procs ON
	procs.id = pv.process_id
WHERE
	enumoptions.field_id = @p1
	AND fv.patient_id = @p2
	AND fv.process_value_id = @p3
	AND fv.form_id = @p4
	AND ev.active = 1
	AND fv.active = 1
   	AND pv.active = 1
   	AND procs.active = 1
	AND enumoptions.active = 1
)
SELECT DISTINCT * FROM enumOptionResultData