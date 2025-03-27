WITH enumValueResultData AS (
SELECT DISTINCT
	enumoptions.id AS id
    ,enumvalues.enum_id AS enum_id
	,enumoptions.enum_option AS enum_option
	,enumoptions.enum_position AS position
	,enumvalues.form_value_id AS form_value_id
FROM enum_options enumoptions
INNER JOIN form_fields form_flds ON
	enumoptions.field_id = form_flds.field_id
LEFT JOIN enum_values enumvalues ON
	enumvalues.enum_id = enumoptions.id
WHERE
	form_flds.form_id = @p1
	AND enumoptions.field_id = @p2
)
SELECT * FROM enumValueResultData
ORDER BY enumValueResultData.position ASC