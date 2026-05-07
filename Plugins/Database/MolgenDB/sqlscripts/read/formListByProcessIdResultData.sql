DECLARE @includeInactive BIT = @p1;

WITH initFormsCreatedAtData AS (
    SELECT
        MIN(forms.created_at) AS initialCreatedAt
    FROM forms forms
),

FilteredProcesses AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY id
                ORDER BY changed_at DESC
            ) rn
        FROM processes
        WHERE id = @p2
    ) p
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR
        (@includeInactive = 1 AND rn = 1)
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
        WHERE (@includeInactive = 1 OR active = 1)
    ) f
    WHERE rn = 1
),

FilteredProcessForms AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY id
                ORDER BY changed_at DESC
            ) rn
        FROM process_forms
        WHERE process_id = @p2
    ) pf
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR
        (@includeInactive = 1 AND rn = 1)
),

formListByProcessIdResultData AS (
    SELECT
        pf.id,
        pf.form_id,
        f.form_name,
        f.form_label,
        pf.form_position,
        f.active,
        ROW_NUMBER() OVER (
            PARTITION BY f.form_name
            ORDER BY f.changed_at DESC
        ) AS rn_name
    FROM FilteredProcessForms pf
    INNER JOIN FilteredProcesses p
        ON p.id = pf.process_id
    INNER JOIN FilteredForms f
        ON f.id = pf.form_id
)

SELECT
    id,
    form_id,
    form_name,
    form_label,
    form_position,
    active,
    initFormsCreatedAtData.initialCreatedAt
FROM formListByProcessIdResultData
CROSS JOIN initFormsCreatedAtData
WHERE rn_name = 1
ORDER BY form_position ASC;