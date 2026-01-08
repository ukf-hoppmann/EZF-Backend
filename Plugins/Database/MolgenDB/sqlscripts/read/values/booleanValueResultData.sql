WITH booleanValueResultData AS (
SELECT DISTINCT
	booleanvalues.id AS id
	,booleanvalues.value AS [value]
	,booleanvalues.form_value_id AS formValueId
FROM boolean_values booleanvalues
INNER JOIN form_values fv ON
	fv.id = booleanvalues.form_value_id
INNER JOIN form_fields fields ON
	fields.form_id = fv.form_id
INNER JOIN process_values pv ON
	pv.id = fv.process_value_id
INNER JOIN processes procs ON
	procs.id = pv.process_id
WHERE
	booleanvalues.field_id = @p1
	AND fv.patient_id = @p2
	AND fv.process_value_id = @p3
	AND fv.form_id = @p4
  	AND fv.active = 1
	AND pv.active = 1
   	AND booleanvalues.active = 1
)
SELECT DISTINCT * FROM booleanValueResultData