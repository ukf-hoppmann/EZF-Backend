DECLARE @isTemplate BIT = @p1;
DECLARE @targetId UNIQUEIDENTIFIER = @p2;
DECLARE @includeInactive BIT = @p3;

WITH SelectedProcess AS (
    SELECT
        p.id AS process_id,
        p.process_name,
        p.active AS process_active,
        CAST(NULL AS uniqueidentifier) AS process_value_id,
        CAST(1 AS int) AS current_step,
        CAST(NULL AS datetime) AS initial_created_at
    FROM processes p
    WHERE
        @isTemplate = 1
        AND p.id = @targetId
        AND NULLIF(LTRIM(RTRIM(CONVERT(varchar(36), p.created_by))), '') IS NOT NULL

    UNION ALL

    SELECT
        p.id AS process_id,
        p.process_name,
        p.active AS process_active,
        pv.id AS process_value_id,
        pv.current_step,
        pv.created_at AS initial_created_at
    FROM process_values pv
    INNER JOIN processes p ON p.id = pv.process_id
    WHERE
        @isTemplate = 0
        AND pv.id = @targetId
        AND pv.active = 1
        AND NULLIF(LTRIM(RTRIM(CONVERT(varchar(36), p.created_by))), '') IS NOT NULL
),
FilteredProcesses AS (
    SELECT *
    FROM (
        SELECT
            p.*,
            ROW_NUMBER() OVER (PARTITION BY p.id ORDER BY p.changed_at DESC) AS rn
        FROM processes p
        INNER JOIN SelectedProcess selected ON selected.process_id = p.id
    ) ranked
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR
        (@includeInactive = 1 AND rn = 1)
),
FilteredForms AS (
    SELECT *
    FROM (
        SELECT
            f.*,
            ROW_NUMBER() OVER (PARTITION BY f.form_name ORDER BY f.changed_at DESC) AS rn
        FROM forms f
        WHERE @includeInactive = 1 OR f.active = 1
    ) ranked
    WHERE rn = 1
),
FilteredProcessForms AS (
    SELECT *
    FROM (
        SELECT
            pf.*,
            ROW_NUMBER() OVER (PARTITION BY pf.id ORDER BY pf.changed_at DESC) AS rn
        FROM process_forms pf
        INNER JOIN SelectedProcess selected ON selected.process_id = pf.process_id
    ) ranked
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR
        (@includeInactive = 1 AND rn = 1)
),
FormRows AS (
    SELECT
        pf.form_id,
        f.form_name,
        f.form_label,
        pf.form_position,
        f.active AS form_active,
        ROW_NUMBER() OVER (
            PARTITION BY f.form_name
            ORDER BY f.changed_at DESC
        ) AS rn_name
    FROM FilteredProcessForms pf
    INNER JOIN FilteredProcesses p ON p.id = pf.process_id
    INNER JOIN FilteredForms f ON f.id = pf.form_id
)
SELECT
    selected.process_id,
    selected.process_name,
    selected.process_active,
    selected.process_value_id,
    selected.current_step,
    selected.initial_created_at,
    forms.form_id,
    forms.form_name,
    forms.form_label,
    forms.form_position,
    forms.form_active
FROM SelectedProcess selected
LEFT JOIN FormRows forms
    ON forms.rn_name = 1
ORDER BY forms.form_position ASC;
