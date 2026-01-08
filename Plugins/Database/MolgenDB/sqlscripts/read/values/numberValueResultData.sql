WITH numberValueResultData AS (
SELECT DISTINCT
	numbervalues.id AS id
	,numbervalues.value AS [value]
	,numbervalues.form_value_id AS formValueId
FROM number_values numbervalues
INNER JOIN form_values fv ON
	fv.id = numbervalues.form_value_id
INNER JOIN form_fields fields ON
	fields.form_id = fv.form_id
INNER JOIN process_values pv ON
	pv.id = fv.process_value_id
INNER JOIN processes procs ON
	procs.id = pv.process_id
WHERE
	numbervalues.field_id = @p1
	AND fv.patient_id = @p2
	AND fv.process_value_id = @p3
	AND fv.form_id = @p4
  	AND fv.active = 1
   	AND pv.active = 1
   	AND numbervalues.active = 1
)
SELECT DISTINCT * FROM numberValueResultData