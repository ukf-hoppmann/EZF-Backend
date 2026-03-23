DECLARE @includeInactive BIT = @p1;

WITH fieldOptionsByFormIdResultData AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY id
                ORDER BY changed_at DESC
            ) rn
        FROM field_options
        WHERE
            CASE 
                WHEN CHARINDEX(';', option_name) > 0 
                THEN LEFT(option_name, CHARINDEX(';', option_name) - 1)
                ELSE option_name
            END = @p2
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
            form_id = @p2
            AND (@includeInactive = 1 OR active = 1)
    ) ff
    WHERE rn = 1
)

SELECT DISTINCT
    fo.id,
    fo.field_id,
    fo.option_name,
    fo.active
FROM fieldOptionsByFormIdResultData fo
INNER JOIN FilteredFormFields ff ON
    CASE 
		WHEN CHARINDEX(';', fo.option_name) > 0 
		THEN LEFT(fo.option_name, CHARINDEX(';', fo.option_name) - 1)
		ELSE fo.option_name
	END = @p2
ORDER BY fo.active ASC;