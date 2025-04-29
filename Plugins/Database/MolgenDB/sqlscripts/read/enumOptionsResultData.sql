WITH enumOptionsResultData AS (
SELECT DISTINCT
	enumoptions.id AS id
	,enumoptions.enum_option AS enum_option
	,enumoptions.enum_position AS position
FROM enum_options enumoptions
INNER JOIN form_fields form_flds ON
	enumoptions.field_id = form_flds.field_id
--LEFT JOIN enum_values enumvalues ON
--	enumvalues.enum_id = enumoptions.id
WHERE
	enumoptions.field_id = @p1
	AND form_flds.form_id = @p2
	AND enumoptions.created_by = @p3
	AND enumoptions.active = 1
)
SELECT * FROM enumOptionsResultData
ORDER BY enumOptionsResultData.position ASC