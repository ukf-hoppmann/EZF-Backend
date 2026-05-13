DECLARE @includeInactive BIT = @p1;

WITH fieldOptionsResultData AS (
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
    fo.option_name,
    fov.option_value AS [value],
    fo.active
FROM fieldOptionsResultData fo
INNER JOIN FilteredFormFields ff
    ON fo.field_id = ff.field_id
INNER JOIN field_option_values fov ON
    fov.field_option_id = fo.id
    AND fov.active = 1
ORDER BY fo.option_name ASC;