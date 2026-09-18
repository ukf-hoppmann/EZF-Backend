DECLARE @isTemplate BIT = @p1;
DECLARE @targetId UNIQUEIDENTIFIER = @p2;
DECLARE @formId UNIQUEIDENTIFIER = @p3;
DECLARE @includeInactive BIT = @p4;

WITH TargetProcess AS (
    SELECT
        @targetId AS process_id,
        CAST(NULL AS uniqueidentifier) AS patient_id,
        CAST(NULL AS uniqueidentifier) AS process_value_id
    WHERE @isTemplate = 1

    UNION ALL

    SELECT
        p.id AS process_id,
        pv.patient_id,
        pv.id AS process_value_id
    FROM process_values pv
    INNER JOIN processes p ON p.id = pv.process_id
    WHERE
        @isTemplate = 0
        AND pv.id = @targetId
        AND pv.active = 1
),
FilteredProcesses AS (
    SELECT *
    FROM (
        SELECT
            p.*,
            ROW_NUMBER() OVER (PARTITION BY p.id ORDER BY p.changed_at DESC) AS rn
        FROM processes p
        INNER JOIN TargetProcess target ON target.process_id = p.id
    ) ranked
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR (@includeInactive = 1 AND rn = 1)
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
        INNER JOIN TargetProcess target ON target.process_id = pf.process_id
    ) ranked
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR (@includeInactive = 1 AND rn = 1)
),
AssignedForm AS (
    SELECT
        f.id AS form_id,
        f.form_name,
        f.form_label,
        pf.form_position,
        f.active AS form_active,
        0 AS form_priority,
        ROW_NUMBER() OVER (
            PARTITION BY f.form_name
            ORDER BY f.changed_at DESC
        ) AS rn_name
    FROM FilteredProcessForms pf
    INNER JOIN FilteredProcesses p ON p.id = pf.process_id
    INNER JOIN FilteredForms f ON f.id = pf.form_id
    WHERE f.id = @formId
),
DirectForm AS (
    SELECT
        f.id AS form_id,
        f.form_name,
        f.form_label,
        CAST(0 AS int) AS form_position,
        f.active AS form_active,
        1 AS form_priority,
        ROW_NUMBER() OVER (
            PARTITION BY f.form_name
            ORDER BY f.changed_at DESC
        ) AS rn_name
    FROM forms f
    WHERE
        f.id = @formId
        AND (@includeInactive = 1 OR f.active = 1)
),
SelectedForm AS (
    SELECT TOP (1)
        form_id,
        form_name,
        form_label,
        form_position,
        form_active
    FROM (
        SELECT * FROM AssignedForm WHERE rn_name = 1
        UNION ALL
        SELECT * FROM DirectForm WHERE rn_name = 1
    ) candidates
    ORDER BY form_priority ASC
),
RootFormValue AS (
    SELECT TOP (1)
        fv.id AS form_value_id,
        fv.created_at
    FROM form_values fv
    INNER JOIN TargetProcess target
        ON target.patient_id = fv.patient_id
        AND target.process_value_id = fv.process_value_id
    WHERE
        @isTemplate = 0
        AND fv.form_id = @formId
        AND fv.active = 1
        AND (
            NOT EXISTS (
                SELECT 1
                FROM form_form_values relation
                WHERE relation.form_value_id = fv.id
                   OR relation.child_form_value_id = fv.id
            )
            OR (
                EXISTS (
                    SELECT 1
                    FROM form_form_values relation
                    WHERE relation.form_value_id = fv.id
                )
                AND NOT EXISTS (
                    SELECT 1
                    FROM form_form_values relation
                    WHERE relation.child_form_value_id = fv.id
                )
            )
        )
    ORDER BY fv.id
)
SELECT
    form.form_id,
    form.form_name,
    form.form_label,
    form.form_position,
    form.form_active,
    target.process_id,
    target.patient_id,
    target.process_value_id,
    root.form_value_id,
    CASE
        WHEN @isTemplate = 0 AND EXISTS (
            SELECT 1
            FROM process_forms pf
            WHERE pf.process_id = target.process_id
              AND pf.form_id = form.form_id
              AND pf.form_position = form.form_position
              AND pf.active = 1
        ) THEN root.form_value_id
        ELSE NULL
    END AS exposed_form_value_id,
    CASE
        WHEN @isTemplate = 0 AND EXISTS (
            SELECT 1
            FROM process_forms pf
            WHERE pf.process_id = target.process_id
              AND pf.form_id = form.form_id
              AND pf.form_position = form.form_position
              AND pf.active = 1
        ) THEN root.created_at
        ELSE NULL
    END AS initial_created_at
FROM TargetProcess target
CROSS JOIN SelectedForm form
LEFT JOIN RootFormValue root ON 1 = 1;
