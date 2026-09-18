DECLARE @includeInactive BIT = @p1;
DECLARE @formId UNIQUEIDENTIFIER = @p2;

WITH FilteredForms AS (
    SELECT *
    FROM (
        SELECT
            f.*,
            ROW_NUMBER() OVER (PARTITION BY f.form_name ORDER BY f.changed_at DESC) AS rn
        FROM forms f
        WHERE f.id = @formId
          AND (@includeInactive = 1 OR f.active = 1)
    ) ranked
    WHERE rn = 1
),
FilteredFields AS (
    SELECT *
    FROM (
        SELECT
            field.*,
            ROW_NUMBER() OVER (PARTITION BY field.field_name ORDER BY field.changed_at DESC) AS rn
        FROM fields field
        WHERE @includeInactive = 1 OR field.active = 1
    ) ranked
    WHERE rn = 1
),
FilteredFormFields AS (
    SELECT *
    FROM (
        SELECT
            ff.*,
            ROW_NUMBER() OVER (PARTITION BY ff.id ORDER BY ff.changed_at DESC) AS rn
        FROM form_fields ff
        WHERE ff.form_id = @formId
          AND (@includeInactive = 1 OR ff.active = 1)
    ) ranked
    WHERE rn = 1
),
FieldRows AS (
    SELECT
        field.id AS field_id,
        field.field_name,
        field.field_label,
        field.field_type,
        ff.field_position AS field_order,
        field.active AS field_active,
        ROW_NUMBER() OVER (
            PARTITION BY field.field_name
            ORDER BY ff.field_position ASC
        ) AS rn_name
    FROM FilteredFormFields ff
    INNER JOIN FilteredForms form ON form.id = ff.form_id
    INNER JOIN FilteredFields field ON field.id = ff.field_id
)
SELECT
    field_id,
    field_name,
    field_label,
    field_type,
    field_order,
    field_active
FROM FieldRows
WHERE rn_name = 1
ORDER BY field_order ASC;
