DECLARE @includeInactive BIT = @p1;

WITH fieldOptionsByFieldIdResultData AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY id
                ORDER BY changed_at DESC
            ) rn
        FROM field_options
        WHERE field_id = @p2
    ) fo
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

SELECT DISTINCT
    fo.id,
    fo.field_id,
    fo.option_name,
    fo.active
FROM fieldOptionsByFieldIdResultData fo
INNER JOIN FilteredFormFields ff
    ON fo.field_id = ff.field_id
ORDER BY fo.active ASC;