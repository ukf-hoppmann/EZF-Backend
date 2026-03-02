DECLARE @includeInactive BIT = @p1;

WITH FilteredProcesses AS (
	SELECT *
	FROM processes
	WHERE id = @p2
),

FilteredForms AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY id
                ORDER BY changed_at DESC
            ) rn
        FROM forms
    ) f
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR
        (@includeInactive = 1 AND rn = 1)
),

formListResultData AS (
	SELECT *
	FROM process_forms
	WHERE process_id = @p2
)

SELECT
    pf.id,
    pf.form_id,
    f.form_name,
    f.form_label,
    pf.form_position,
    f.active
FROM formListResultData pf
INNER JOIN FilteredProcesses p
    ON p.id = pf.process_id
INNER JOIN FilteredForms f
    ON f.id = pf.form_id
ORDER BY pf.form_position ASC;