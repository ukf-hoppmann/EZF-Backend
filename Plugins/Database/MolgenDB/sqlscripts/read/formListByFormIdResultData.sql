DECLARE @includeInactive BIT = @p1;

WITH initFormsCreatedAtData AS (
    SELECT
        MIN(forms.created_at) AS initialCreatedAt
    FROM forms forms
),

FilteredForms AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY form_name
                ORDER BY changed_at DESC
            ) rn
        FROM forms
        WHERE 
            (@includeInactive = 1 OR active = 1) 
            AND id = @p2
    ) f
    WHERE rn = 1
),

formListByFormIdResultData AS (
    SELECT
        ff.id,
        ff.form_name,
        ff.form_label,
        ff.active,
        ROW_NUMBER() OVER (
            PARTITION BY ff.form_name
            ORDER BY ff.changed_at DESC
        ) AS rn_name
    FROM FilteredForms ff

)

SELECT
    id,
    form_name,
    form_label,
    active,
    initFormsCreatedAtData.initialCreatedAt
FROM formListByFormIdResultData
CROSS JOIN initFormsCreatedAtData
WHERE rn_name = 1
ORDER BY id ASC;