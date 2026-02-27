DECLARE @includeInactive BIT = @p1;

WITH FilteredForms AS (
        SELECT *
        FROM forms
        WHERE id = @p2
),

FilteredFields AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY id
                ORDER BY changed_at DESC
            ) rn
        FROM fields
    ) fld
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR
        (@includeInactive = 1 AND rn = 1)
),

fieldListResultData AS (
    SELECT *
    FROM form_fields
    WHERE form_id = @p2
)

SELECT
    fld.id,
    fld.field_name,
    fld.field_label,
    fld.field_type,
    ff.field_mandatory,
    ff.field_position AS field_order,
    fld.active
FROM fieldListResultData ff
INNER JOIN FilteredForms f
    ON f.id = ff.form_id
INNER JOIN FilteredFields fld
    ON fld.id = ff.field_id
ORDER BY ff.field_position ASC;