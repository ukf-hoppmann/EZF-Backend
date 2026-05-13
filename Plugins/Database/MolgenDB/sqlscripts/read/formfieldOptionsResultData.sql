WITH formfieldOptionsResultData AS (
SELECT DISTINCT
	fieldoptions.id AS id
	,fieldoptions.option_name AS [option]
	,fieldoptions.field_id AS fieldId
	,ffo.form_field_id AS formFieldId
FROM field_options fieldoptions
INNER JOIN form_field_options ffo ON
	ffo.field_option_id = fieldoptions.id
INNER JOIN form_fields ff ON
	ff.id = ffo.form_field_id
WHERE
	fieldoptions.field_id = @p1
	AND ff.field_id = @p1
   	AND ffo.active = 1
	AND fieldoptions.active = 1
)
SELECT DISTINCT * FROM formfieldOptionsResultData