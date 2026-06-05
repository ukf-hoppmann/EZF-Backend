DECLARE @fieldId UNIQUEIDENTIFIER = @p1;

SELECT
    fieldoptions.id AS id,
    fieldoptions.option_name AS [option],
    fieldfo.field_id AS fieldId,
    formfo.form_field_id AS formFieldId
FROM field_field_options AS fieldfo
INNER JOIN field_options AS fieldoptions
    ON fieldoptions.id = fieldfo.field_option_id
INNER JOIN form_field_options AS formfo
    ON formfo.field_option_id = fieldfo.field_option_id
INNER JOIN form_fields AS formfields
    ON formfields.id = formfo.form_field_id
WHERE
    fieldfo.field_id = @fieldId
    AND formfields.field_id = @fieldId
    AND fieldfo.active = 1
    AND formfo.active = 1
ORDER BY
    fieldoptions.option_name ASC,
    formfo.form_field_id ASC;