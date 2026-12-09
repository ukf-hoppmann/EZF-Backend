DECLARE @fieldId UNIQUEIDENTIFIER = @p1;
DECLARE @formId UNIQUEIDENTIFIER = @p2;
DECLARE @childFormValueLabel VARCHAR(256) = LOWER('CHILD_FORMVALUE_LABEL');

WITH FieldOptions AS (
    SELECT
        option_row.id,
        option_row.option_name,
        option_row.active AS option_active,
        link.active AS field_option_active
    FROM field_field_options link
    INNER JOIN field_options option_row ON option_row.id = link.field_option_id
    INNER JOIN form_fields ff ON ff.field_id = link.field_id
    WHERE
        ff.field_id = @fieldId
        AND ff.form_id = @formId
        AND link.active = 1
)
SELECT
    option_row.id AS option_id,
    option_row.option_name,
    CASE
        WHEN LOWER(option_row.option_name) = @childFormValueLabel
            THEN child_values.existing_values
        WHEN option_row.field_option_active = 1 THEN 'true'
        ELSE 'false'
    END AS option_value,
    option_row.option_active,
    option_attributes.attributes_json AS option_attributes
FROM FieldOptions option_row
OUTER APPLY (
    SELECT
        CASE
            WHEN COUNT(attribute_row.option_attribute) = 0 THEN NULL
            ELSE N'[' + STRING_AGG(
                CAST(
                    N'"' + STRING_ESCAPE(
                        CONVERT(NVARCHAR(MAX), attribute_row.option_attribute),
                        'json'
                    ) + N'"'
                    AS NVARCHAR(MAX)
                ),
                N','
            ) WITHIN GROUP (ORDER BY attribute_row.option_attribute) + N']'
        END AS attributes_json
    FROM field_option_attributes AS attribute_row
    WHERE attribute_row.field_option_id = option_row.id
) AS option_attributes
OUTER APPLY (
    SELECT STRING_AGG(
        LOWER(CONVERT(NVARCHAR(256), child_ff.field_id)),
        ','
    ) AS existing_values
    FROM form_field_options child_link
    INNER JOIN form_fields child_ff ON child_ff.id = child_link.form_field_id
    WHERE
        child_link.field_option_id = option_row.id
        AND child_link.active = 1
        AND child_ff.active = 1
) child_values
ORDER BY option_row.option_name ASC;
