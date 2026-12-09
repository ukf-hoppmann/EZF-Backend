SET NOCOUNT ON;

DECLARE @username NVARCHAR(256) = @p1;
DECLARE @template BIT = @p2;
DECLARE @requestUserId UNIQUEIDENTIFIER;

SELECT TOP (1)
    @requestUserId = u.id
FROM users AS u
WHERE u.username LIKE (@username + '%')
ORDER BY u.id;

IF @requestUserId IS NULL
BEGIN
    THROW 51020, 'No user found for dataset export.', 1;
END;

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
AccessiblePatients AS (
    SELECT DISTINCT
        p.id,
        p.first_name,
        p.last_name,
        p.primary_hospital_id,
        p.sex,
        p.date_of_birth,
        p.created_by
    FROM patients AS p
    INNER JOIN users AS creator
        ON creator.id = p.created_by
),
FormTree AS (
    SELECT
        cpf.process_id,
        pv.id AS process_value_id,
        pv.patient_id,
        cpf.form_id,
        root_form_value.id AS current_form_value_id,
        root_form_value.id AS internal_root_form_value_id,
        CAST(NULL AS UNIQUEIDENTIFIER) AS parent_form_value_id,
        CAST(NULL AS UNIQUEIDENTIFIER) AS parent_field_id,
        cpf.form_position,
        root_form_value.created_at AS form_value_created_at,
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
       AND pv.active = 1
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
    WHERE cpf.rn_id = 1

    UNION ALL

    SELECT
        parent_tree.process_id,
        parent_tree.process_value_id,
        parent_tree.patient_id,
        child_value.form_id,
        child_value.id AS current_form_value_id,
        CAST(NULL AS UNIQUEIDENTIFIER) AS internal_root_form_value_id,
        parent_tree.current_form_value_id AS parent_form_value_id,
        ffv.field_id AS parent_field_id,
        0 AS form_position,
        child_value.created_at AS form_value_created_at,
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
        ft.parent_form_value_id,
        ft.parent_field_id,
        COALESCE(cpf.form_position, ft.form_position) AS form_position,
        ft.form_value_created_at,
        ft.depth
    FROM FormTree AS ft
    LEFT JOIN CurrentProcessForms AS cpf
        ON cpf.process_id = ft.process_id
       AND cpf.form_id = ft.form_id
       AND cpf.rn_id = 1
),
ProcessDatasets AS (
    SELECT
        p.id AS patient_id,
        p.primary_hospital_id,
        pv.id AS process_value_id,
        JSON_QUERY((
            SELECT
                CONVERT(NVARCHAR(36), p.id) AS id,
                COALESCE(p.first_name, '') AS first_name,
                COALESCE(p.last_name, '') AS last_name,
                COALESCE(p.primary_hospital_id, '') AS primary_hospital_id,
                COALESCE(p.sex, '') AS sex,
                COALESCE(CONVERT(NVARCHAR(10), p.date_of_birth, 23), '') AS date_of_birth,

                JSON_QUERY(
                    CASE
                        WHEN p.created_by <> @requestUserId THEN (
                        SELECT
                            CONVERT(NVARCHAR(36), creator.id) AS id,
                            COALESCE(creator.username, '') AS username,
                            COALESCE(creator.first_name, '') AS first_name,
                            COALESCE(creator.last_name, '') AS last_name,
                            creator.api_key AS api_key,
                            CONVERT(NVARCHAR(36), @requestUserId) AS created_by,

                            CASE
                                WHEN creator.created_at IS NULL THEN NULL
                                ELSE
                                    CONVERT(NVARCHAR(19), creator.created_at, 126)
                                    + CASE
                                        WHEN DATEPART(NANOSECOND, CONVERT(DATETIME2(7), creator.created_at)) = 0
                                            THEN ''
                                        ELSE
                                            '.' + LEFT(
                                                RIGHT(
                                                    '000000000' +
                                                    CONVERT(
                                                        NVARCHAR(9),
                                                        DATEPART(NANOSECOND, CONVERT(DATETIME2(7), creator.created_at))
                                                    ),
                                                    9
                                                ),
                                                9 - PATINDEX(
                                                    '%[^0]%',
                                                    REVERSE(
                                                        RIGHT(
                                                            '000000000' +
                                                            CONVERT(
                                                                NVARCHAR(9),
                                                                DATEPART(NANOSECOND, CONVERT(DATETIME2(7), creator.created_at))
                                                            ),
                                                            9
                                                        )
                                                    )
                                                ) + 1
                                            )
                                      END
                            END AS created_at,
                            CASE
                                WHEN creator.changed_at IS NULL THEN NULL
                                ELSE
                                    CONVERT(NVARCHAR(19), creator.changed_at, 126)
                                    + CASE
                                        WHEN DATEPART(NANOSECOND, CONVERT(DATETIME2(7), creator.changed_at)) = 0
                                            THEN ''
                                        ELSE
                                            '.' + LEFT(
                                                RIGHT(
                                                    '000000000' +
                                                    CONVERT(
                                                        NVARCHAR(9),
                                                        DATEPART(NANOSECOND, CONVERT(DATETIME2(7), creator.changed_at))
                                                    ),
                                                    9
                                                ),
                                                9 - PATINDEX(
                                                    '%[^0]%',
                                                    REVERSE(
                                                        RIGHT(
                                                            '000000000' +
                                                            CONVERT(
                                                                NVARCHAR(9),
                                                                DATEPART(NANOSECOND, CONVERT(DATETIME2(7), creator.changed_at))
                                                            ),
                                                            9
                                                        )
                                                    )
                                                ) + 1
                                            )
                                      END
                            END AS changed_at
                        FOR JSON PATH, WITHOUT_ARRAY_WRAPPER, INCLUDE_NULL_VALUES
                        )
                        ELSE NULL
                    END
                ) AS createdBy,

                JSON_QUERY((
                    SELECT
                        CONVERT(NVARCHAR(36), process_definition.id) AS process_id,
                        process_definition.process_name,
                        CONVERT(NVARCHAR(36), pv.id) AS process_value_id,
                        pv.active,

                        CONVERT(NVARCHAR(19), pv.created_at, 120)
                        + '.'
                        + RIGHT(
                            '000000000' +
                            CONVERT(
                                NVARCHAR(9),
                                DATEPART(NANOSECOND, CONVERT(DATETIME2(7), pv.created_at))
                            ),
                            9
                        ) AS created_at,

                        JSON_QUERY((
                            SELECT
                                CONVERT(NVARCHAR(36), ft.form_id) AS form_id,
                                form_definition.form_name,
                                form_definition.form_label,
                                ft.form_position,
                                form_definition.active,

                                CASE
                                    WHEN ft.depth > 0
                                        THEN CONVERT(NVARCHAR(36), ft.current_form_value_id)
                                    ELSE NULL
                                END AS form_value_id,

                                 CASE
                                    WHEN ft.depth > 1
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
                                    WHEN ft.depth > 0
                                        THEN CONVERT(NVARCHAR(36), ft.parent_field_id)
                                    ELSE NULL
                                END AS __parent_field_id,

                                CASE
                                    WHEN ft.form_value_created_at IS NULL
                                        THEN NULL
                                    ELSE
                                        CONVERT(NVARCHAR(19), ft.form_value_created_at, 120)
                                        + '.'
                                        + RIGHT(
                                            '000000000' +
                                            CONVERT(
                                                NVARCHAR(9),
                                                DATEPART(
                                                    NANOSECOND,
                                                    CONVERT(DATETIME2(7), ft.form_value_created_at)
                                                )
                                            ),
                                            9
                                        )
                                END AS created_at,

                                JSON_QUERY((
                                    SELECT
                                        CONVERT(NVARCHAR(36), field_definition.id) AS field_id,
                                        field_definition.field_name,
                                        field_definition.field_label,
                                        field_definition.field_type,

                                        CASE UPPER(field_definition.field_type)
                                            WHEN 'BOOL' THEN
                                                CASE
                                                    WHEN bool_value.value IS NULL THEN NULL
                                                    WHEN bool_value.value = 1 THEN 'true'
                                                    ELSE 'false'
                                                END
                                            WHEN 'INTEGER' THEN
                                                CASE
                                                    WHEN number_value.value IS NULL THEN NULL
                                                    ELSE CONVERT(NVARCHAR(64), CONVERT(BIGINT, number_value.value))
                                                END
                                            WHEN 'FLOAT' THEN
                                                CASE
                                                    WHEN number_value.value IS NULL THEN NULL
                                                    ELSE CONVERT(NVARCHAR(64), number_value.value)
                                                END
                                            WHEN 'ENUM' THEN CONVERT(NVARCHAR(36), enum_value.enum_id)
                                            WHEN 'DATE' THEN
                                                CASE
                                                    WHEN date_value.[start] IS NULL THEN NULL
                                                    ELSE CONVERT(NVARCHAR(10), date_value.[start], 23)
                                                END
                                            WHEN 'DATETIME' THEN
                                                CASE
                                                    WHEN date_value.[start] IS NULL THEN NULL
                                                    ELSE
                                                        CONVERT(NVARCHAR(19), date_value.[start], 120)
                                                        + CASE
                                                            WHEN DATEPART(NANOSECOND, CONVERT(DATETIME2(7), date_value.[start])) = 0
                                                                THEN ''
                                                            ELSE
                                                                '.' + RIGHT(
                                                                    '000000000' +
                                                                    CONVERT(
                                                                        NVARCHAR(9),
                                                                        DATEPART(NANOSECOND, CONVERT(DATETIME2(7), date_value.[start]))
                                                                    ),
                                                                    9
                                                                )
                                                          END
                                                END
                                            WHEN 'STR' THEN text_value.[value]
                                            ELSE NULL
                                        END AS field_value,

                                        form_field.field_position AS field_order,
                                        field_definition.active,

                                        JSON_QUERY(
                                            CASE
                                                WHEN EXISTS (
                                                    SELECT 1
                                                    FROM enum_options AS enum_option_exists
                                                    WHERE
                                                        enum_option_exists.field_id = field_definition.id
                                                        AND enum_option_exists.active = 1
                                                )
                                                THEN (
                                                    SELECT
                                                        CASE WHEN @template = 1 THEN NULL ELSE CONVERT(NVARCHAR(36), enum_option.id) END AS id,
                                                        enum_option.enum_option AS [option],
                                                        enum_option.enum_position AS position,
                                                        enum_option.active
                                                    FROM enum_options AS enum_option
                                                    WHERE
                                                        enum_option.field_id = field_definition.id
                                                        AND enum_option.active = 1
                                                    ORDER BY enum_option.enum_position
                                                    FOR JSON PATH, INCLUDE_NULL_VALUES
                                                )
                                                ELSE NULL
                                            END
                                        ) AS enum_options,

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
                                                        CASE WHEN @template = 1 THEN NULL ELSE CONVERT(NVARCHAR(36), field_option.id) END AS id,
                                                        field_option.option_name AS [option],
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
                                                                        FOR JSON PATH, WITHOUT_ARRAY_WRAPPER, INCLUDE_NULL_VALUES
                                                                    )
                                                                    ELSE NULL
                                                                END
                                                                ELSE NULL
                                                            END
                                                        ) AS value,
                                                        CASE
                                                            WHEN LOWER(field_option.option_name) = 'child_formvalue_label'
                                                                THEN NULL
                                                            ELSE field_option.active
                                                        END AS active,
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
                                                    INNER JOIN form_fields AS option_form_field
                                                        ON option_form_field.field_id = field_link.field_id
                                                       AND option_form_field.form_id = ft.form_id
                                                    WHERE
                                                        field_link.field_id = field_definition.id
                                                        AND field_link.active = 1
                                                    ORDER BY field_option.option_name
                                                    FOR JSON PATH, INCLUDE_NULL_VALUES
                                                )
                                                ELSE NULL
                                            END
                                        ) AS field_options

                                    FROM CurrentFormFields AS form_field
                                    INNER JOIN CurrentFields AS field_definition
                                        ON field_definition.id = form_field.field_id
                                       AND field_definition.rn_name = 1

                                    OUTER APPLY (
                                        SELECT TOP (1)
                                            fv.id
                                        FROM form_values AS fv
                                        WHERE
                                            fv.id = ft.current_form_value_id
                                            AND fv.patient_id = p.id
                                            AND fv.process_value_id = ft.process_value_id
                                            AND fv.form_id = ft.form_id
                                            AND fv.active = 1
                                        ORDER BY fv.id
                                    ) AS selected_form_value

                                    OUTER APPLY (
                                        SELECT TOP (1)
                                            tv.[value]
                                        FROM text_values AS tv
                                        WHERE
                                            tv.form_value_id = selected_form_value.id
                                            AND tv.field_id = field_definition.id
                                            AND tv.active = 1
                                    ) AS text_value

                                    OUTER APPLY (
                                        SELECT TOP (1)
                                            bv.[value]
                                        FROM boolean_values AS bv
                                        WHERE
                                            bv.form_value_id = selected_form_value.id
                                            AND bv.field_id = field_definition.id
                                            AND bv.active = 1
                                    ) AS bool_value

                                    OUTER APPLY (
                                        SELECT TOP (1)
                                            nv.[value]
                                        FROM number_values AS nv
                                        WHERE
                                            nv.form_value_id = selected_form_value.id
                                            AND nv.field_id = field_definition.id
                                            AND nv.active = 1
                                    ) AS number_value

                                    OUTER APPLY (
                                        SELECT TOP (1)
                                            dv.[start]
                                        FROM datetime_values AS dv
                                        WHERE
                                            dv.form_value_id = selected_form_value.id
                                            AND dv.field_id = field_definition.id
                                            AND dv.active = 1
                                    ) AS date_value

                                    OUTER APPLY (
                                        SELECT TOP (1)
                                            option_row.id AS enum_id
                                        FROM enum_values AS value_row
                                        INNER JOIN enum_options AS option_row
                                            ON option_row.id = value_row.enum_id
                                        WHERE
                                            value_row.form_value_id = selected_form_value.id
                                            AND option_row.field_id = field_definition.id
                                            AND value_row.active = 1
                                            AND option_row.active = 1
                                        ORDER BY
                                            COALESCE(value_row.changed_at, value_row.created_at) DESC,
                                            value_row.id DESC
                                    ) AS enum_value

                                    WHERE
                                        form_field.form_id = ft.form_id
                                        AND form_field.rn_id = 1
                                    ORDER BY form_field.field_position
                                    FOR JSON PATH, INCLUDE_NULL_VALUES
                                )) AS form_fields

                            FROM FormTreeWithPosition AS ft
                            INNER JOIN CurrentForms AS form_definition
                                ON form_definition.id = ft.form_id
                               AND form_definition.rn_name = 1
                            WHERE
                                ft.process_value_id = pv.id
                                AND ft.patient_id = p.id
                            ORDER BY ft.form_position, ft.depth, ft.current_form_value_id
                            FOR JSON PATH
                        )) AS forms
                    FROM processes AS process_definition
                    WHERE
                        process_definition.id = pv.process_id
                        AND LTRIM(RTRIM(COALESCE(CONVERT(NVARCHAR(256), process_definition.created_by), ''))) <> ''
                FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
                )) AS process
            FROM users AS creator
            WHERE creator.id = p.created_by
        FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
        )) AS dataset_json
    FROM AccessiblePatients AS p
    INNER JOIN process_values AS pv
        ON pv.patient_id = p.id
       AND pv.active = 1
    INNER JOIN processes AS process_definition_check
        ON process_definition_check.id = pv.process_id
       AND LTRIM(RTRIM(COALESCE(CONVERT(NVARCHAR(256), process_definition_check.created_by), ''))) <> ''
)
SELECT
    patient_id,
    primary_hospital_id,
    process_value_id,
    dataset_json
FROM ProcessDatasets
ORDER BY patient_id, process_value_id
OPTION (MAXRECURSION 32);
