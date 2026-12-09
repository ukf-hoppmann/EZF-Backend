SET NOCOUNT ON;

DECLARE @processValueId UNIQUEIDENTIFIER = @p1;

WITH CurrentForms AS (
    SELECT
        f.id,
        f.form_name,
        f.form_label,
        f.active,
        ROW_NUMBER() OVER (
            PARTITION BY f.form_name
            ORDER BY f.changed_at DESC
        ) AS rn_name
    FROM forms AS f
    WHERE f.active = 1
),
CurrentProcessForms AS (
    SELECT
        pf.id,
        pf.process_id,
        pf.form_id,
        pf.form_position,
        pf.active,
        ROW_NUMBER() OVER (
            PARTITION BY pf.id
            ORDER BY pf.changed_at DESC
        ) AS rn_id
    FROM process_forms AS pf
    WHERE pf.active = 1
),
CurrentFields AS (
    SELECT
        f.id,
        f.field_name,
        f.field_label,
        f.field_type,
        f.active,
        ROW_NUMBER() OVER (
            PARTITION BY f.field_name
            ORDER BY f.changed_at DESC
        ) AS rn_name
    FROM fields AS f
    WHERE f.active = 1
),
CurrentFormFields AS (
    SELECT
        ff.id,
        ff.form_id,
        ff.field_id,
        ff.field_position,
        ff.active,
        ROW_NUMBER() OVER (
            PARTITION BY ff.id
            ORDER BY ff.changed_at DESC
        ) AS rn_id
    FROM form_fields AS ff
    WHERE ff.active = 1
),
FormTree AS (
    SELECT
        cpf.process_id,
        pv.id AS process_value_id,
        pv.patient_id,
        cpf.form_id,
        root_form_value.id AS current_form_value_id,
        root_form_value.id AS internal_root_form_value_id,
        root_form_value.created_at AS form_value_created_at,
        CAST(NULL AS UNIQUEIDENTIFIER) AS parent_form_value_id,
        CAST(NULL AS UNIQUEIDENTIFIER) AS parent_field_id,
        cpf.form_position,
        0 AS depth
    FROM CurrentProcessForms AS cpf
    INNER JOIN CurrentForms AS cf
        ON cf.id = cpf.form_id
       AND cf.rn_name = 1
    INNER JOIN processes AS process_for_forms
        ON process_for_forms.id = cpf.process_id
       AND process_for_forms.active = 1
    INNER JOIN process_values AS pv
        ON pv.process_id = cpf.process_id
    OUTER APPLY (
        SELECT TOP (1)
            fv.id,
            fv.created_at
        FROM form_values AS fv
        WHERE
            fv.patient_id = pv.patient_id
            AND fv.process_value_id = pv.id
            AND fv.form_id = cpf.form_id
            AND fv.active = 1
            AND (
                NOT EXISTS (
                    SELECT 1
                    FROM form_form_values AS ffv
                    WHERE
                        ffv.form_value_id = fv.id
                        OR ffv.child_form_value_id = fv.id
                )
                OR (
                    EXISTS (
                        SELECT 1
                        FROM form_form_values AS ffv_parent
                        WHERE ffv_parent.form_value_id = fv.id
                    )
                    AND NOT EXISTS (
                        SELECT 1
                        FROM form_form_values AS ffv_child
                        WHERE ffv_child.child_form_value_id = fv.id
                    )
                )
            )
        ORDER BY fv.id
    ) AS root_form_value
    WHERE
        cpf.rn_id = 1
        AND cpf.process_id = pv.process_id
        AND pv.id = @processValueId

    UNION ALL

    SELECT
        parent_tree.process_id,
        parent_tree.process_value_id,
        parent_tree.patient_id,
        child_value.form_id,
        child_value.id AS current_form_value_id,
        CAST(NULL AS UNIQUEIDENTIFIER) AS internal_root_form_value_id,
        child_value.created_at AS form_value_created_at,
        parent_tree.current_form_value_id AS parent_form_value_id,
        ffv.field_id AS parent_field_id,
        0 AS form_position,
        parent_tree.depth + 1 AS depth
    FROM FormTree AS parent_tree
    INNER JOIN form_form_values AS ffv
        ON ffv.form_value_id = parent_tree.current_form_value_id
       AND ffv.active = 1
    INNER JOIN CurrentFormFields AS parent_form_field
        ON parent_form_field.form_id = parent_tree.form_id
       AND parent_form_field.field_id = ffv.field_id
       AND parent_form_field.rn_id = 1
    INNER JOIN CurrentFields AS parent_field_definition
        ON parent_field_definition.id = ffv.field_id
       AND parent_field_definition.active = 1
       AND UPPER(parent_field_definition.field_type) = 'FORM'
    INNER JOIN form_values AS child_value
        ON child_value.id = ffv.child_form_value_id
       AND child_value.active = 1
       AND child_value.patient_id = parent_tree.patient_id
       AND child_value.process_value_id = parent_tree.process_value_id
    INNER JOIN CurrentForms AS child_form_definition
        ON child_form_definition.id = child_value.form_id
       AND child_form_definition.rn_name = 1
    WHERE
        parent_tree.current_form_value_id IS NOT NULL
        AND child_value.form_id IS NOT NULL
        AND parent_tree.depth < 32
),
FormTreeWithPosition AS (
    SELECT
        ft.process_id,
        ft.process_value_id,
        ft.patient_id,
        ft.form_id,
        ft.current_form_value_id,
        ft.internal_root_form_value_id,
        ft.form_value_created_at,
        ft.parent_form_value_id,
        ft.parent_field_id,
        COALESCE(cpf.form_position, ft.form_position) AS form_position,
        ft.depth
    FROM FormTree AS ft
    LEFT JOIN CurrentProcessForms AS cpf
        ON cpf.process_id = ft.process_id
       AND cpf.form_id = ft.form_id
       AND cpf.rn_id = 1
)
SELECT
    pv.id AS process_value_id,
    (
        SELECT
            CONVERT(NVARCHAR(36), process_definition.id) AS process_id,
            CONVERT(NVARCHAR(36), pv.id) AS process_value_id,
            process_definition.process_name,
            pv.current_step,
            pv.active AS active,
            JSON_QUERY((
                SELECT
                    CONVERT(NVARCHAR(36), ft.form_id) AS form_id,
                    form_definition.form_label,
                    -- Child form positions are not part of the process-value tree response.
                    CASE
                        WHEN ft.depth = 0 THEN ft.form_position
                        ELSE NULL
                    END AS form_position,
                    CONVERT(NVARCHAR(36), ft.current_form_value_id) AS form_value_id,
                    form_definition.active AS active,
                    CASE
                        WHEN ft.depth > 0
                            THEN CONVERT(NVARCHAR(36), ft.parent_form_value_id)
                        ELSE NULL
                    END AS parent_form_value_id,
                    CASE
                        WHEN ft.depth = 0
                            THEN CONVERT(NVARCHAR(36), ft.internal_root_form_value_id)
                        ELSE NULL
                    END AS __root_form_value_id,
                    CASE
                        WHEN ft.depth > 0
                            THEN CONVERT(NVARCHAR(36), ft.parent_form_value_id)
                        ELSE NULL
                    END AS __parent_form_value_id,
                    CASE
                        WHEN ft.form_value_created_at IS NOT NULL
                            THEN CONVERT(NVARCHAR(33), CONVERT(DATETIME2(7), ft.form_value_created_at), 126)
                        ELSE NULL
                    END AS __form_value_created_at,
                    CASE
                        WHEN ft.depth > 0
                            THEN CONVERT(NVARCHAR(36), ft.parent_field_id)
                        ELSE NULL
                    END AS __parent_field_id,
                    -- Emit form fields only when this instance has actual child-form instances.
                    -- Scalar fields are deliberately excluded from this endpoint's response.
                    JSON_QUERY(
                        CASE
                            WHEN EXISTS (
                                SELECT 1
                                FROM FormTreeWithPosition AS child_ft
                                WHERE
                                    child_ft.process_value_id = ft.process_value_id
                                    AND child_ft.patient_id = ft.patient_id
                                    AND child_ft.parent_form_value_id = ft.current_form_value_id
                            )
                            THEN (
                                SELECT
                                    CONVERT(NVARCHAR(36), field_definition.id) AS field_id,
                                    field_definition.field_label,
                                    field_definition.field_type,
                                    field_definition.active AS active,
                                    (
                                        SELECT TOP (1)
                                            CONVERT(NVARCHAR(36), child_form.form_id)
                                        FROM form_form_fields AS child_form
                                        WHERE
                                            child_form.field_id = field_definition.id
                                            AND child_form.active = 1
                                        ORDER BY child_form.form_id
                                    ) AS child_form_id,
                                    JSON_QUERY(
                                        CASE
                                            WHEN EXISTS (
                                                SELECT 1
                                                FROM field_field_options AS field_link_exists
                                                INNER JOIN field_options AS field_option_exists
                                                    ON field_option_exists.id = field_link_exists.field_option_id
                                                WHERE
                                                    field_link_exists.field_id = field_definition.id
                                                    AND field_link_exists.active = 1
                                            )
                                            THEN (
                                                SELECT
                                                    CONVERT(NVARCHAR(36), field_option.id) AS id,
                                                    field_option.option_name AS [option],
                                                    field_option.active AS active,
                                                    JSON_QUERY((
                                                        SELECT
                                                            CASE
                                                                WHEN COUNT(option_attribute.option_attribute) = 0 THEN NULL
                                                                ELSE N'[' + STRING_AGG(
                                                                    CAST(
                                                                        N'"' + STRING_ESCAPE(
                                                                            CONVERT(NVARCHAR(MAX), option_attribute.option_attribute),
                                                                            'json'
                                                                        ) + N'"'
                                                                        AS NVARCHAR(MAX)
                                                                    ),
                                                                    N','
                                                                ) WITHIN GROUP (ORDER BY option_attribute.option_attribute) + N']'
                                                            END
                                                        FROM field_option_attributes AS option_attribute
                                                        WHERE option_attribute.field_option_id = field_option.id
                                                    )) AS attributes,
                                                    JSON_QUERY(
                                                        CASE
                                                            WHEN LOWER(field_option.option_name) = 'child_formvalue_label'
                                                            THEN CASE
                                                                WHEN EXISTS (
                                                                    SELECT 1
                                                                    FROM form_field_options AS child_link_exists
                                                                    INNER JOIN form_fields AS child_field_exists
                                                                        ON child_field_exists.id = child_link_exists.form_field_id
                                                                    WHERE
                                                                        child_link_exists.field_option_id = field_option.id
                                                                        AND child_link_exists.active = 1
                                                                        AND child_field_exists.active = 1
                                                                )
                                                                THEN (
                                                                    SELECT
                                                                        JSON_QUERY(
                                                                            '[' +
                                                                            STRING_AGG(
                                                                                '"' + STRING_ESCAPE(
                                                                                    LOWER(CONVERT(NVARCHAR(256), child_field.field_id)),
                                                                                    'json'
                                                                                ) + '"',
                                                                                ','
                                                                            ) +
                                                                            ']'
                                                                        ) AS [active]
                                                                    FROM form_field_options AS child_link
                                                                    INNER JOIN form_fields AS child_field
                                                                        ON child_field.id = child_link.form_field_id
                                                                    WHERE
                                                                        child_link.field_option_id = field_option.id
                                                                        AND child_link.active = 1
                                                                        AND child_field.active = 1
                                                                    FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
                                                                )
                                                                ELSE NULL
                                                            END
                                                            ELSE NULL
                                                        END
                                                    ) AS value
                                                FROM field_field_options AS field_link
                                                INNER JOIN field_options AS field_option
                                                    ON field_option.id = field_link.field_option_id
                                                INNER JOIN form_fields AS option_form_field
                                                    ON option_form_field.field_id = field_link.field_id
                                                   AND option_form_field.form_id = ft.form_id
                                                WHERE
                                                    field_link.field_id = field_definition.id
                                                    AND field_link.active = 1
                                                ORDER BY field_option.option_name
                                                FOR JSON PATH
                                            )
                                            ELSE NULL
                                        END
                                    ) AS field_options
                                FROM CurrentFormFields AS form_field
                                INNER JOIN CurrentFields AS field_definition
                                    ON field_definition.id = form_field.field_id
                                   AND field_definition.rn_name = 1
                                WHERE
                                    form_field.form_id = ft.form_id
                                    AND form_field.rn_id = 1
                                    AND UPPER(field_definition.field_type) = 'FORM'
                                ORDER BY form_field.field_position
                                FOR JSON PATH
                            )
                            ELSE NULL
                        END
                    ) AS form_fields
                FROM FormTreeWithPosition AS ft
                INNER JOIN CurrentForms AS form_definition
                    ON form_definition.id = ft.form_id
                   AND form_definition.rn_name = 1
                WHERE
                    ft.process_value_id = pv.id
                    AND ft.patient_id = pv.patient_id
                ORDER BY ft.form_position, ft.depth, ft.current_form_value_id
                FOR JSON PATH
            )) AS forms
        FROM processes AS process_definition
        WHERE
            process_definition.id = pv.process_id
            AND process_definition.active = 1
        FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
    ) AS process_json
FROM process_values AS pv
WHERE
    pv.id = @processValueId
    AND EXISTS (
        SELECT 1
        FROM processes AS process_definition_check
        WHERE
            process_definition_check.id = pv.process_id
            AND process_definition_check.active = 1
    )
ORDER BY pv.id
OPTION (MAXRECURSION 32);
