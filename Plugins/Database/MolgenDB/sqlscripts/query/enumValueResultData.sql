WITH enumValueResultData AS (
SELECT DISTINCT
	enumvalues.id AS id
	,enumvalues.enum_id AS enum_id
	,enumoptions.enum_option AS [option]
FROM enum_values enumvalues
INNER JOIN enum_options enumoptions ON
	enumoptions.id = enumvalues.enum_id
INNER JOIN form_values formvalues ON
	formvalues.id = enumvalues.form_value_id
WHERE
	enumvalues.form_value_id = @p1
	AND formvalues.patient_id = @p2
	AND formvalues.form_id = @p3
	AND formvalues.process_id = @p4
	AND enumoptions.field_id = @p5
	AND enumvalues.active = 1
)
SELECT * FROM enumValueResultData