DECLARE @includeInactive BIT = @p1;

WITH enumOptionsResultData AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY id
                ORDER BY changed_at DESC
            ) rn
        FROM enum_options
        WHERE field_id = @p2
    ) eo
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR
        (@includeInactive = 1 AND rn = 1)
),

FilteredFormFields AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY id
                ORDER BY changed_at DESC
            ) rn
        FROM form_fields
        WHERE 
            field_id = @p2
            AND form_id = @p3
            AND (@includeInactive = 1 OR active = 1)
    ) ff
    WHERE rn = 1
)

SELECT
    eo.id,
    eo.enum_option,
    eo.enum_position AS position,
    eo.active
FROM enumOptionsResultData eo
INNER JOIN FilteredFormFields ff
    ON eo.field_id = ff.field_id
ORDER BY eo.enum_position ASC;