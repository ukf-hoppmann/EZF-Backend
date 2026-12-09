SET NOCOUNT ON;

DECLARE @processId UNIQUEIDENTIFIER = @p1;
DECLARE @includeInactive BIT = @p2;

WITH CurrentProcesses AS (
    SELECT
        p.id,
        p.process_name,
        p.active,
        ROW_NUMBER() OVER (PARTITION BY p.id ORDER BY p.changed_at DESC) AS rn_id
    FROM processes AS p
    WHERE p.id = @processId
      AND (@includeInactive = 1 OR p.active = 1)
),
CurrentForms AS (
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
    WHERE @includeInactive = 1 OR f.active = 1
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
    WHERE @includeInactive = 1 OR pf.active = 1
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
    WHERE @includeInactive = 1 OR f.active = 1
),
CurrentEnumOptions AS (
    -- Enum options are versioned independently from their field definitions.
    -- Keep the latest row per option when inactive definitions are requested;
    -- otherwise expose active options only.
    SELECT
        eo.id,
        eo.field_id,
        eo.enum_option,
        eo.enum_position,
        eo.active,
        ROW_NUMBER() OVER (
            PARTITION BY eo.id
            ORDER BY eo.changed_at DESC
        ) AS rn_id
    FROM enum_options AS eo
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
    WHERE @includeInactive = 1 OR ff.active = 1
),
CurrentChildFormLinks AS (
    -- A relationship can be deactivated and replaced by a newer row.
    -- When inactive definitions are requested, use only the latest row for each pair.
    SELECT
        link.form_id,
        link.field_id,
        link.active,
        ROW_NUMBER() OVER (
            PARTITION BY link.form_id, link.field_id
            ORDER BY link.changed_at DESC
        ) AS rn_relation
    FROM form_form_fields AS link
    WHERE @includeInactive = 1 OR link.active = 1
),
TemplateFormTree AS (
    -- Root forms directly assigned to the process definition.
    SELECT
        cpf.process_id,
        cpf.form_id,
        cpf.form_position,
        0 AS depth,
        CAST(CONVERT(NVARCHAR(36), cpf.form_id) AS NVARCHAR(MAX)) AS node_path,
        CAST(NULL AS NVARCHAR(MAX)) AS parent_node_path,
        CAST(NULL AS UNIQUEIDENTIFIER) AS parent_field_id
    FROM CurrentProcessForms AS cpf
    INNER JOIN CurrentForms AS root_form
        ON root_form.id = cpf.form_id
       AND root_form.rn_name = 1
    INNER JOIN CurrentProcesses AS process_definition
        ON process_definition.id = cpf.process_id
       AND process_definition.rn_id = 1
    WHERE
        cpf.rn_id = 1
        AND cpf.process_id = @processId

    UNION ALL

    -- Child form definitions are linked from the parent FORM field.
    -- form_form_fields.form_id is the child form; field_id is the parent field.
    SELECT
        parent_tree.process_id,
        child_link.form_id,
        0 AS form_position,
        parent_tree.depth + 1 AS depth,
        CAST(
            parent_tree.node_path
            + N'/' + CONVERT(NVARCHAR(36), parent_form_field.field_id)
            + N'/' + CONVERT(NVARCHAR(36), child_link.form_id)
            AS NVARCHAR(MAX)
        ) AS node_path,
        parent_tree.node_path AS parent_node_path,
        parent_form_field.field_id AS parent_field_id
    FROM TemplateFormTree AS parent_tree
    INNER JOIN CurrentFormFields AS parent_form_field
        ON parent_form_field.form_id = parent_tree.form_id
       AND parent_form_field.rn_id = 1
    INNER JOIN CurrentFields AS parent_field_definition
        ON parent_field_definition.id = parent_form_field.field_id
       AND parent_field_definition.rn_name = 1
       AND UPPER(parent_field_definition.field_type) = 'FORM'
    INNER JOIN CurrentChildFormLinks AS child_link
        ON child_link.field_id = parent_form_field.field_id
       AND child_link.rn_relation = 1
    INNER JOIN CurrentForms AS child_form
        ON child_form.id = child_link.form_id
       AND child_form.rn_name = 1
    WHERE parent_tree.depth < 32
),
TemplateFormTreeWithPosition AS (
    SELECT
        tree.process_id,
        tree.form_id,
        tree.form_position,
        tree.depth,
        tree.node_path,
        tree.parent_node_path,
        tree.parent_field_id
    FROM TemplateFormTree AS tree
)
SELECT
    CAST(NULL AS UNIQUEIDENTIFIER) AS process_value_id,
    (
        SELECT
            CONVERT(NVARCHAR(36), process_definition.id) AS process_id,
            process_definition.process_name,
            CAST(1 AS INT) AS current_step,
            process_definition.active AS active,
            JSON_QUERY((
                SELECT
                    CONVERT(NVARCHAR(36), ft.form_id) AS form_id,
                    form_definition.form_name,
                    form_definition.form_label,
                    ft.form_position,
                    form_definition.active AS active,
                    CONVERT(NVARCHAR(4000), ft.node_path) AS __tree_node_id,
                    CASE
                        WHEN ft.parent_node_path IS NOT NULL
                            THEN CONVERT(NVARCHAR(4000), ft.parent_node_path)
                        ELSE NULL
                    END AS __parent_tree_node_id,
                    CASE
                        WHEN ft.parent_field_id IS NOT NULL
                            THEN CONVERT(NVARCHAR(36), ft.parent_field_id)
                        ELSE NULL
                    END AS __parent_field_id,
                    JSON_QUERY((
                        SELECT
                            CONVERT(NVARCHAR(36), field_definition.id) AS field_id,
                            field_definition.field_name,
                            field_definition.field_label,
                            field_definition.field_type AS field_type,
                            form_field.field_position AS field_order,
                            field_definition.active AS active,
                            JSON_QUERY(
                                CASE
                                    WHEN EXISTS (
                                        SELECT 1
                                        FROM CurrentEnumOptions AS enum_option_exists
                                        WHERE
                                            enum_option_exists.field_id = field_definition.id
                                            AND (
                                                (@includeInactive = 1 AND enum_option_exists.rn_id = 1)
                                                OR (@includeInactive = 0 AND enum_option_exists.active = 1)
                                            )
                                    )
                                    THEN (
                                        SELECT
                                            CONVERT(NVARCHAR(36), enum_option.id) AS id,
                                            enum_option.enum_option AS [option],
                                            enum_option.enum_position AS position,
                                            enum_option.active AS active
                                        FROM CurrentEnumOptions AS enum_option
                                        WHERE
                                            enum_option.field_id = field_definition.id
                                            AND (
                                                (@includeInactive = 1 AND enum_option.rn_id = 1)
                                                OR (@includeInactive = 0 AND enum_option.active = 1)
                                            )
                                        ORDER BY enum_option.enum_position
                                        FOR JSON PATH
                                    )
                                    ELSE NULL
                                END
                            ) AS enum_options,
                            (
                                SELECT TOP (1)
                                    CONVERT(NVARCHAR(36), child_form.form_id)
                                FROM CurrentChildFormLinks AS child_form
                                WHERE
                                    child_form.field_id = field_definition.id
                                    AND child_form.rn_relation = 1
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
                                            AND (@includeInactive = 1 OR field_link_exists.active = 1)
                                            AND (@includeInactive = 1 OR field_option_exists.active = 1)
                                    )
                                    THEN (
                                        SELECT
                                            CONVERT(NVARCHAR(36), field_option.id) AS id,
                                            field_option.option_name AS [option],
                                            JSON_QUERY(
                                                CASE
                                                    WHEN LOWER(field_option.option_name) = 'child_formvalue_label'
                                                    THEN CASE
                                                        WHEN EXISTS (
                                                            SELECT 1
                                                            FROM form_field_options AS child_link_exists
                                                            INNER JOIN CurrentFormFields AS child_field_exists
                                                                ON child_field_exists.id = child_link_exists.form_field_id
                                                               AND child_field_exists.rn_id = 1
                                                            WHERE
                                                                child_link_exists.field_option_id = field_option.id
                                                                AND (@includeInactive = 1 OR child_link_exists.active = 1)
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
                                                            INNER JOIN CurrentFormFields AS child_field
                                                                ON child_field.id = child_link.form_field_id
                                                               AND child_field.rn_id = 1
                                                            WHERE
                                                                child_link.field_option_id = field_option.id
                                                                AND (@includeInactive = 1 OR child_link.active = 1)
                                                            FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
                                                        )
                                                        ELSE NULL
                                                    END
                                                    ELSE NULL
                                                END
                                            ) AS value,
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
                                            )) AS attributes
                                        FROM field_field_options AS field_link
                                        INNER JOIN field_options AS field_option
                                            ON field_option.id = field_link.field_option_id
                                        INNER JOIN CurrentFormFields AS option_form_field
                                            ON option_form_field.field_id = field_link.field_id
                                           AND option_form_field.form_id = ft.form_id
                                           AND option_form_field.rn_id = 1
                                        WHERE
                                            field_link.field_id = field_definition.id
                                            AND (@includeInactive = 1 OR field_link.active = 1)
                                            AND (@includeInactive = 1 OR field_option.active = 1)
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
                        ORDER BY form_field.field_position
                        FOR JSON PATH
                    )) AS form_fields

                FROM TemplateFormTreeWithPosition AS ft
                INNER JOIN CurrentForms AS form_definition
                    ON form_definition.id = ft.form_id
                   AND form_definition.rn_name = 1
                WHERE ft.process_id = process_definition.id
                ORDER BY ft.form_position, ft.depth, ft.node_path
                FOR JSON PATH, INCLUDE_NULL_VALUES
            )) AS forms
        FROM CurrentProcesses AS process_definition
        WHERE
            process_definition.id = @processId
            AND process_definition.rn_id = 1
        FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
    ) AS process_json
WHERE EXISTS (
    SELECT 1
    FROM CurrentProcesses AS process_definition_check
    WHERE process_definition_check.id = @processId
      AND process_definition_check.rn_id = 1
)
OPTION (MAXRECURSION 32);
