WITH enumOptionResultData AS (
SELECT DISTINCT
	enumoptions.id AS id
	,enumoptions.enum_option AS [option]
FROM enum_options enumoptions
INNER JOIN enum_values ev ON
	ev.enum_id = enumoptions.id
INNER JOIN form_values fv ON
	fv.id = ev.form_value_id
INNER JOIN form_fields fields ON
	fields.form_id = fv.form_id
INNER JOIN process_values processvalues ON
	processvalues.id = fv.process_value_id
   	AND processvalues.active = 1
INNER JOIN processes procs ON
	procs.id = processvalues.process_id
   	AND procs.active = 1
INNER JOIN patient_identifiers patidentifiers ON
	patidentifiers.patient_id = fv.patient_id
WHERE
	enumoptions.field_id = @p1
	AND fv.id IS NOT NULL
	AND fv.patient_id = @p2
	AND fv.process_value_id = @p3
	AND fv.form_id = @p4
	AND fv.created_by = @p5
	AND enumoptions.active = 1
	AND ev.active = 1
	AND fv.active = 1
)
SELECT * FROM enumOptionResultData