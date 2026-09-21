DECLARE @username NVARCHAR(256) = @p1;
DECLARE @template BIT = @p2;

WITH CurrentUser AS (
    SELECT TOP (1) id
    FROM users
    WHERE username = @username
),
AccessiblePatients AS (
    SELECT DISTINCT
        patient_row.id,
        patient_row.first_name,
        patient_row.last_name,
        patient_row.primary_hospital_id,
        patient_row.sex,
        patient_row.date_of_birth,
        patient_row.created_by
    FROM patients patient_row
    INNER JOIN users creator
        ON creator.id = patient_row.created_by
),
FormTree AS (
    SELECT
        process_form.process_id,
        form_value.process_value_id,
        form_value.patient_id,
        process_form.form_id,
        form_value.id AS form_value_id,
        CAST(NULL AS UNIQUEIDENTIFIER) AS parent_form_value_id,
        CAST(NULL AS UNIQUEIDENTIFIER) AS parent_field_id,
        process_form.form_position,
        0 AS depth
    FROM process_forms process_form
    INNER JOIN process_values process_instance
        ON process_instance.process_id = process_form.process_id
       AND process_instance.active = 1
    INNER JOIN form_values form_value
        ON form_value.form_id = process_form.form_id
       AND form_value.process_value_id = process_instance.id
       AND form_value.active = 1
    WHERE process_form.active = 1
      AND NOT EXISTS (
          SELECT 1
          FROM form_form_values existing_child_link
          WHERE existing_child_link.child_form_value_id = form_value.id
            AND existing_child_link.active = 1
      )

    UNION ALL

    SELECT
        parent_tree.process_id,
        parent_tree.process_value_id,
        parent_tree.patient_id,
        child_value.form_id,
        child_value.id AS form_value_id,
        parent_tree.form_value_id,
        form_link.fieldId,
        0 AS form_position,
        parent_tree.depth + 1
    FROM FormTree parent_tree
    INNER JOIN RecursiveChildFormView form_link
        ON form_link.formValueId = parent_tree.form_value_id
       AND form_link.active = 1
    INNER JOIN form_values child_value
        ON child_value.id = form_link.childFormValueId
       AND child_value.active = 1
    WHERE parent_tree.depth < 32
),
ProcessDatasets AS (
    SELECT
        patient_row.id AS patient_id,
        patient_row.primary_hospital_id,
        process_value.id AS process_value_id,
        (
            SELECT
                patient_row.id AS id,
                patient_row.first_name,
                patient_row.last_name,
                patient_row.primary_hospital_id,
                patient_row.sex,
                patient_row.date_of_birth,
                CASE
                    WHEN patient_row.created_by <> request_user.id THEN JSON_QUERY((
                        SELECT
                            creator.id,
                            creator.username,
                            creator.first_name,
                            creator.last_name,
                            creator.api_key,
                            creator.created_by,
                            creator.created_at,
                            creator.changed_at
                        FOR JSON PATH, WITHOUT_ARRAY_WRAPPER, INCLUDE_NULL_VALUES
                    ))
                END AS createdBy,
                JSON_QUERY((
                    SELECT
                        process_definition.id AS process_id,
                        process_definition.process_name,
                        process_value.id AS process_value_id,
                        process_value.active,
                        process_value.created_at AS created_at,
                        JSON_QUERY((
                            SELECT
                                form_tree.form_id,
                                form_definition.form_name,
                                form_definition.form_label,
                                form_tree.form_position,
                                form_definition.active,
                                form_tree.form_value_id,
                                form_tree.parent_form_value_id,
                                form_tree.parent_field_id,
                                JSON_QUERY((
                                    SELECT
                                        field_row.id AS field_id,
                                        field_row.field_name,
                                        field_row.field_label,
                                        field_row.field_type,
                                        CASE UPPER(field_row.field_type)
                                            WHEN 'STR' THEN text_value.value
                                            WHEN 'BOOL' THEN CONVERT(NVARCHAR(5), bool_value.value)
                                            WHEN 'INTEGER' THEN CONVERT(NVARCHAR(64), number_value.value)
                                            WHEN 'FLOAT' THEN CONVERT(NVARCHAR(64), number_value.value)
                                            WHEN 'DATE' THEN CONVERT(NVARCHAR(32), date_value.start, 126)
                                            WHEN 'DATETIME' THEN CONVERT(NVARCHAR(32), date_value.start, 126)
                                            WHEN 'ENUM' THEN enum_value.enumValue
                                            ELSE NULL
                                        END AS field_value,
                                        field_position AS field_order,
                                        field_row.active,
                                        JSON_QUERY((
                                            SELECT
                                                enum_option.id,
                                                enum_option.enum_option AS [option],
                                                enum_option.enum_position AS position,
                                                enum_option.active
                                            FROM enum_options enum_option
                                            WHERE enum_option.field_id = field_row.id
                                            ORDER BY enum_option.enum_position
                                            FOR JSON PATH, INCLUDE_NULL_VALUES
                                        )) AS enum_options,
                                        JSON_QUERY((
                                            SELECT
                                                field_option.id,
                                                field_option.option_name AS [option],
                                                CASE
                                                    WHEN LOWER(field_option.option_name) = 'child_formvalue_label'
                                                    THEN JSON_QUERY((
                                                        SELECT STRING_AGG(LOWER(CONVERT(NVARCHAR(256), child_field.field_id)), ',') AS [on]
                                                        FROM form_field_options child_link
                                                        INNER JOIN form_fields child_field
                                                            ON child_field.id = child_link.form_field_id
                                                        WHERE child_link.field_option_id = field_option.id
                                                          AND child_link.active = 1
                                                          AND child_field.active = 1
                                                        FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
                                                    ))
                                                    ELSE NULL
                                                END AS value,
                                                field_option.active
                                            FROM field_field_options field_link
                                            INNER JOIN field_options field_option
                                                ON field_option.id = field_link.field_option_id
                                            INNER JOIN form_fields option_form_field
                                                ON option_form_field.field_id = field_link.field_id
                                               AND option_form_field.form_id = form_tree.form_id
                                            WHERE field_link.field_id = field_row.id
                                              AND field_link.active = 1
                                            ORDER BY field_option.option_name
                                            FOR JSON PATH, INCLUDE_NULL_VALUES
                                        )) AS field_options
                                    FROM form_fields form_field
                                    INNER JOIN fields field_row
                                        ON field_row.id = form_field.field_id
                                       AND field_row.active = 1
                                    OUTER APPLY (
                                        SELECT TOP (1) form_value.id
                                        FROM form_values form_value
                                        WHERE form_value.id = form_tree.form_value_id
                                          AND form_value.patient_id = patient_row.id
                                          AND form_value.form_id = form_tree.form_id
                                          AND form_value.active = 1
                                        ORDER BY form_value.id
                                    ) selected_form_value
                                    LEFT JOIN text_values text_value
                                        ON text_value.form_value_id = selected_form_value.id
                                       AND text_value.field_id = field_row.id
                                       AND text_value.active = 1
                                    LEFT JOIN boolean_values bool_value
                                        ON bool_value.form_value_id = selected_form_value.id
                                       AND bool_value.field_id = field_row.id
                                       AND bool_value.active = 1
                                    LEFT JOIN number_values number_value
                                        ON number_value.form_value_id = selected_form_value.id
                                       AND number_value.field_id = field_row.id
                                       AND number_value.active = 1
                                    LEFT JOIN datetime_values date_value
                                        ON date_value.form_value_id = selected_form_value.id
                                       AND date_value.field_id = field_row.id
                                       AND date_value.active = 1
                                    LEFT JOIN ProcessValueViewForEnums enum_value
                                        ON enum_value.process_value_id = process_value.id
                                       AND enum_value.fieldId = field_row.id
                                    WHERE form_field.form_id = form_tree.form_id
                                      AND form_field.active = 1
                                    ORDER BY field_position
                                    FOR JSON PATH, INCLUDE_NULL_VALUES
                                )) AS form_fields
                            FROM FormTree form_tree
                            INNER JOIN forms form_definition
                                ON form_definition.id = form_tree.form_id
                               AND form_definition.active = 1
                            WHERE form_tree.process_value_id = process_value.id
                              AND form_tree.patient_id = patient_row.id
                            ORDER BY form_tree.form_position, form_tree.form_value_id
                            FOR JSON PATH, INCLUDE_NULL_VALUES
                        )) AS forms
                    FROM processes process_definition
                    WHERE process_definition.id = process_value.process_id
                FOR JSON PATH, WITHOUT_ARRAY_WRAPPER, INCLUDE_NULL_VALUES
                )) AS process
            FOR JSON PATH, WITHOUT_ARRAY_WRAPPER, INCLUDE_NULL_VALUES
        ) AS dataset_json
    FROM AccessiblePatients patient_row
    INNER JOIN process_values process_value
        ON process_value.patient_id = patient_row.id
       AND process_value.active = 1
    INNER JOIN processes process_definition
        ON process_definition.id = process_value.process_id
    CROSS JOIN CurrentUser request_user
    LEFT JOIN users creator
        ON creator.id = patient_row.created_by
)
SELECT
    patient_id,
    primary_hospital_id,
    process_value_id,
    dataset_json
FROM ProcessDatasets
ORDER BY patient_id, process_value_id
OPTION (MAXRECURSION 32);
