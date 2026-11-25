DECLARE @includeInactive BIT = @p1;
DECLARE @fieldId UNIQUEIDENTIFIER = @p2;
DECLARE @formId UNIQUEIDENTIFIER = @p3;

WITH FilteredOptions AS (
    SELECT *
    FROM (
        SELECT
            option_row.*,
            ROW_NUMBER() OVER (PARTITION BY option_row.id ORDER BY option_row.changed_at DESC) AS rn
        FROM enum_options option_row
        WHERE option_row.field_id = @fieldId
    ) ranked
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR (@includeInactive = 1 AND rn = 1)
),
FilteredFormFields AS (
    SELECT *
    FROM (
        SELECT
            ff.*,
            ROW_NUMBER() OVER (PARTITION BY ff.id ORDER BY ff.changed_at DESC) AS rn
        FROM form_fields ff
        WHERE ff.field_id = @fieldId
          AND ff.form_id = @formId
          AND (@includeInactive = 1 OR ff.active = 1)
    ) ranked
    WHERE rn = 1
)
SELECT
    option_row.id AS option_id,
    option_row.enum_option AS option_name,
    option_row.enum_position AS option_position,
    option_row.active AS option_active
FROM FilteredOptions option_row
INNER JOIN FilteredFormFields ff ON ff.field_id = option_row.field_id
ORDER BY option_row.enum_position ASC;
