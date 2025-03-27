WITH enumValueResultData AS (
SELECT DISTINCT
	enumoptions.id AS id
	,enumoptions.enum_option AS enum_option
FROM enum_options enumoptions
INNER JOIN form_fields form_flds ON
	enumoptions.field_id = form_flds.field_id
WHERE
	form_flds.form_id = @p1
	AND enumoptions.field_id = @p2
)
SELECT * FROM enumValueResultData