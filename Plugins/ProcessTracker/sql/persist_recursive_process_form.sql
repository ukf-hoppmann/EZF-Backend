SET NOCOUNT ON;
SET XACT_ABORT ON;

BEGIN TRY
    DECLARE @Username NVARCHAR(256) = @p1;
    DECLARE @PatientId UNIQUEIDENTIFIER = TRY_CONVERT(UNIQUEIDENTIFIER, @p2);
    DECLARE @ProcessValueId UNIQUEIDENTIFIER = TRY_CONVERT(UNIQUEIDENTIFIER, @p3);
    DECLARE @RootFormJson NVARCHAR(MAX) = @p4;

    DECLARE @UserId UNIQUEIDENTIFIER;
    DECLARE @RootFormId UNIQUEIDENTIFIER;
    DECLARE @ParentFormValueId UNIQUEIDENTIFIER;
    DECLARE @ParentFormId UNIQUEIDENTIFIER;
    DECLARE @ResolvedParentFormValueId UNIQUEIDENTIFIER;
    DECLARE @RootPivotFieldId UNIQUEIDENTIFIER;

    IF @PatientId IS NULL
        THROW 51201, 'Recursive form patient_id is not a valid UUID.', 1;
    IF @ProcessValueId IS NULL
        THROW 51202, 'Recursive form process_value_id is not a valid UUID.', 1;
    IF @RootFormJson IS NULL OR ISJSON(@RootFormJson) <> 1
        THROW 51203, 'Recursive form JSON is missing or invalid.', 1;

    SELECT TOP (1) @UserId = u.id
    FROM users AS u
    WHERE u.username LIKE (@Username + '%')
    ORDER BY u.id;

    IF @UserId IS NULL
        THROW 51204, 'Authenticated user was not found.', 1;

    SET @RootFormId = TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@RootFormJson, '$.form_id'));
    SET @ParentFormValueId = TRY_CONVERT(
        UNIQUEIDENTIFIER,
        JSON_VALUE(@RootFormJson, '$.parent_form_value_id')
    );

    IF @RootFormId IS NULL
        THROW 51205, 'Recursive form is missing a valid form_id.', 1;
    IF @ParentFormValueId IS NULL
        THROW 51206, 'Recursive form is missing a valid parent_form_value_id.', 1;

    SELECT TOP (1) @ParentFormId = fv.form_id
    FROM form_values AS fv
    WHERE fv.id = @ParentFormValueId
      AND fv.active = 1;

    IF @ParentFormId IS NULL
        THROW 51207, 'Parent form ID not found for parent form value.', 1;

    SELECT TOP (1) @ResolvedParentFormValueId = fv.id
    FROM form_values AS fv
    WHERE
        fv.patient_id = @PatientId
        AND fv.process_value_id = @ProcessValueId
        AND fv.form_id = @ParentFormId
        AND fv.active = 1
        AND (
            NOT EXISTS (
                SELECT 1
                FROM form_form_values AS ffv
                WHERE ffv.form_value_id = fv.id
                   OR ffv.child_form_value_id = fv.id
            )
            OR (
                EXISTS (
                    SELECT 1
                    FROM form_form_values AS ffv
                    WHERE ffv.form_value_id = fv.id
                )
                AND NOT EXISTS (
                    SELECT 1
                    FROM form_form_values AS ffv2
                    WHERE ffv2.child_form_value_id = fv.id
                )
            )
        )
    ORDER BY fv.id;

    SET @ResolvedParentFormValueId = COALESCE(
        @ResolvedParentFormValueId,
        @ParentFormValueId
    );

    SELECT TOP (1) @RootPivotFieldId = fff.field_id
    FROM form_form_fields AS fff
    WHERE fff.form_id = @RootFormId
      AND fff.active = 1;

    /*
     * Explicit LIFO work stack.
     * 1 = process form
     * 2 = process one field before child recursion
     * 3 = complete one field after all child recursion
     * 4 = insert_values()
     * 5 = prepare one child form and continue depth-first
     */
    DECLARE @TaskStack TABLE (
        task_id BIGINT NOT NULL PRIMARY KEY,
        task_type TINYINT NOT NULL,
        form_json NVARCHAR(MAX) NULL,
        field_json NVARCHAR(MAX) NULL,
        current_form_id UNIQUEIDENTIFIER NULL,
        parent_form_id UNIQUEIDENTIFIER NULL,
        inherited_parent_form_value_id UNIQUEIDENTIFIER NULL,
        pivot_field_id UNIQUEIDENTIFIER NULL,
        is_root BIT NOT NULL,
        prepared BIT NOT NULL,
        field_ordinal INT NULL,
        field_id UNIQUEIDENTIFIER NULL,
        child_index INT NULL,
        related_task_id BIGINT NULL
    );

    DECLARE @ChildFormLinks TABLE (
        field_post_task_id BIGINT NOT NULL,
        ordinal INT NOT NULL,
        form_id UNIQUEIDENTIFIER NOT NULL,
        PRIMARY KEY (field_post_task_id, ordinal)
    );

    DECLARE @NextTaskId BIGINT = 0;

    SET @NextTaskId += 1;
    INSERT INTO @TaskStack (
        task_id, task_type, form_json, field_json,
        current_form_id, parent_form_id, inherited_parent_form_value_id,
        pivot_field_id, is_root, prepared, field_ordinal, field_id,
        child_index, related_task_id
    )
    VALUES (
        @NextTaskId, 1, @RootFormJson, NULL,
        @RootFormId, @ParentFormId, @ResolvedParentFormValueId,
        @RootPivotFieldId, 1, 1, NULL, NULL, NULL, NULL
    );

    DECLARE
        @TaskId BIGINT,
        @TaskType TINYINT,
        @TaskFormJson NVARCHAR(MAX),
        @TaskFieldJson NVARCHAR(MAX),
        @TaskCurrentFormId UNIQUEIDENTIFIER,
        @TaskParentFormId UNIQUEIDENTIFIER,
        @TaskInheritedParentFormValueId UNIQUEIDENTIFIER,
        @TaskPivotFieldId UNIQUEIDENTIFIER,
        @TaskIsRoot BIT,
        @TaskPrepared BIT,
        @TaskFieldOrdinal INT,
        @TaskFieldId UNIQUEIDENTIFIER,
        @TaskChildIndex INT,
        @TaskRelatedTaskId BIGINT;

    DECLARE @FormJson NVARCHAR(MAX);
    DECLARE @CurrentFormId UNIQUEIDENTIFIER;
    DECLARE @ParentFormIdForTask UNIQUEIDENTIFIER;
    DECLARE @InheritedParentFormValueId NVARCHAR(36);
    DECLARE @PivotFieldIdForTask UNIQUEIDENTIFIER;
    DECLARE @PivotFieldId UNIQUEIDENTIFIER;
    DECLARE @IsRoot BIT;
    DECLARE @UserIdParam UNIQUEIDENTIFIER = @UserId;
    DECLARE @PatientIdParam UNIQUEIDENTIFIER = @PatientId;
    DECLARE @ProcessValueIdParam UNIQUEIDENTIFIER = @ProcessValueId;
    DECLARE @FieldOrdinal INT;
    DECLARE @FieldJson NVARCHAR(MAX);
    DECLARE @FieldName NVARCHAR(512);
    DECLARE @FieldLabel NVARCHAR(512);
    DECLARE @FieldType NVARCHAR(64);
    DECLARE @FieldId UNIQUEIDENTIFIER;
    DECLARE @FieldAbbreviation NVARCHAR(512);
    DECLARE @FieldActive BIT;

    WHILE EXISTS (SELECT 1 FROM @TaskStack)
    BEGIN
        SELECT TOP (1)
            @TaskId = task_id,
            @TaskType = task_type,
            @TaskFormJson = form_json,
            @TaskFieldJson = field_json,
            @TaskCurrentFormId = current_form_id,
            @TaskParentFormId = parent_form_id,
            @TaskInheritedParentFormValueId = inherited_parent_form_value_id,
            @TaskPivotFieldId = pivot_field_id,
            @TaskIsRoot = is_root,
            @TaskPrepared = prepared,
            @TaskFieldOrdinal = field_ordinal,
            @TaskFieldId = field_id,
            @TaskChildIndex = child_index,
            @TaskRelatedTaskId = related_task_id
        FROM @TaskStack
        ORDER BY task_id DESC;

        DELETE FROM @TaskStack WHERE task_id = @TaskId;

        SET @FormJson = @TaskFormJson;
        SET @CurrentFormId = @TaskCurrentFormId;
        SET @ParentFormIdForTask = @TaskParentFormId;
        SET @InheritedParentFormValueId = CONVERT(NVARCHAR(36), @TaskInheritedParentFormValueId);
        SET @PivotFieldIdForTask = @TaskPivotFieldId;
        SET @IsRoot = @TaskIsRoot;

        /* =============================================================
           TASK 1: process one form
           ============================================================= */
        IF @TaskType = 1
        BEGIN
            DECLARE @FormName NVARCHAR(512) = JSON_VALUE(@FormJson, '$.form_name');
            DECLARE @FormLabel NVARCHAR(512) = COALESCE(
                JSON_VALUE(@FormJson, '$.form_label'),
                @FormName
            );
            DECLARE @FormActive BIT = COALESCE(
                TRY_CONVERT(BIT, JSON_VALUE(@FormJson, '$.active')),
                1
            );

            IF @CurrentFormId IS NULL
                THROW 51210, 'Recursive form has no form ID.', 1;
            IF @FormName IS NULL OR LTRIM(RTRIM(@FormName)) = ''
                THROW 51211, 'Recursive form has no form_name.', 1;

            IF @IsRoot = 0 AND @TaskPrepared = 0
            BEGIN
                DECLARE @ResolvedFormId UNIQUEIDENTIFIER;

                SELECT TOP (1) @ResolvedFormId = f.id
                FROM forms AS f
                WHERE f.form_name = @FormName
                  AND f.active = 1;

                SET @CurrentFormId = COALESCE(
                    @ResolvedFormId,
                    TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@FormJson, '$.form_id')),
                    @CurrentFormId,
                    NEWID()
                );

                IF NOT EXISTS (SELECT 1 FROM forms WHERE id = @CurrentFormId)
                BEGIN
                    INSERT INTO forms (id, form_name, form_label, active, created_by)
                    VALUES (@CurrentFormId, @FormName, @FormLabel, @FormActive, @UserIdParam);
                END
                ELSE
                BEGIN
                    UPDATE forms
                    SET
                        form_name = @FormName,
                        form_label = @FormLabel,
                        active = @FormActive,
                        created_by = @UserIdParam,
                        changed_at = SYSDATETIME()
                    WHERE id = @CurrentFormId
                      AND (
                          form_name <> @FormName
                          OR form_label <> @FormLabel
                          OR active <> @FormActive
                      );
                END;
            END;

            SET @NextTaskId += 1;
            INSERT INTO @TaskStack (
                task_id, task_type, form_json, field_json,
                current_form_id, parent_form_id, inherited_parent_form_value_id,
                pivot_field_id, is_root, prepared, field_ordinal, field_id,
                child_index, related_task_id
            )
            VALUES (
                @NextTaskId, 4, @FormJson, NULL,
                @CurrentFormId, @ParentFormIdForTask,
                TRY_CONVERT(UNIQUEIDENTIFIER, @TaskInheritedParentFormValueId),
                @PivotFieldIdForTask, @IsRoot, 1, NULL, NULL, NULL, NULL
            );

            DECLARE push_field_cursor CURSOR LOCAL FAST_FORWARD FOR
                SELECT TRY_CONVERT(INT, j.[key]), j.value
                FROM OPENJSON(@FormJson, '$.form_fields') AS j
                ORDER BY TRY_CONVERT(INT, j.[key]) DESC;

            OPEN push_field_cursor;
            FETCH NEXT FROM push_field_cursor INTO @TaskFieldOrdinal, @TaskFieldJson;
            WHILE @@FETCH_STATUS = 0
            BEGIN
                SET @NextTaskId += 1;
                INSERT INTO @TaskStack (
                    task_id, task_type, form_json, field_json,
                    current_form_id, parent_form_id, inherited_parent_form_value_id,
                    pivot_field_id, is_root, prepared, field_ordinal, field_id,
                    child_index, related_task_id
                )
                VALUES (
                    @NextTaskId, 2, NULL, @TaskFieldJson,
                    @CurrentFormId, @ParentFormIdForTask,
                    TRY_CONVERT(UNIQUEIDENTIFIER, @TaskInheritedParentFormValueId),
                    @PivotFieldIdForTask, @IsRoot, 1, @TaskFieldOrdinal, NULL, NULL, NULL
                );
                FETCH NEXT FROM push_field_cursor INTO @TaskFieldOrdinal, @TaskFieldJson;
            END;
            CLOSE push_field_cursor;
            DEALLOCATE push_field_cursor;
        END

        /* =============================================================
           TASK 2: insert_fields() before child recursion
           ============================================================= */
        ELSE IF @TaskType = 2
        BEGIN
            SET @FieldJson = @TaskFieldJson;
            SET @FieldOrdinal = @TaskFieldOrdinal;
            SET @FieldId = @TaskFieldId;

            SET @FieldName = JSON_VALUE(@FieldJson, '$.field_name');
            SET @FieldLabel = COALESCE(
                JSON_VALUE(@FieldJson, '$.field_label'),
                @FieldName
            );
            SET @FieldType = UPPER(COALESCE(JSON_VALUE(@FieldJson, '$.field_type'), ''));
            SET @FieldAbbreviation = COALESCE(
                JSON_VALUE(@FieldJson, '$.field_abbreviation'),
                CONVERT(NVARCHAR(36), NEWID())
            );
            SET @FieldActive = COALESCE(
                TRY_CONVERT(BIT, JSON_VALUE(@FieldJson, '$.active')),
                1
            );
            SET @FieldId = TRY_CONVERT(
                UNIQUEIDENTIFIER,
                JSON_VALUE(@FieldJson, '$.field_id')
            );

            IF @FieldName IS NULL OR LTRIM(RTRIM(@FieldName)) = ''
                THROW 51113, 'Recursive form field is missing field_name.', 1;

            IF @FieldType = ''
                THROW 51114, 'Recursive form field is missing field_type.', 1;

            SELECT TOP (1)
                @FieldId = f.id
            FROM fields AS f
            WHERE
                f.field_name = @FieldName
                AND f.field_type = JSON_VALUE(@FieldJson, '$.field_type')
                AND f.active = 1;

            IF @FieldId IS NULL
                SET @FieldId = COALESCE(
                    TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@FieldJson, '$.field_id')),
                    NEWID()
                );

            IF NOT EXISTS (
                SELECT 1
                FROM fields
                WHERE id = @FieldId
            )
            BEGIN
                INSERT INTO fields (
                    id,
                    field_name,
                    field_label,
                    field_abbreviation,
                    field_type,
                    active,
                    created_by
                )
                VALUES (
                    @FieldId,
                    @FieldName,
                    @FieldLabel,
                    @FieldAbbreviation,
                    JSON_VALUE(@FieldJson, '$.field_type'),
                    @FieldActive,
                    @UserIdParam
                );
            END
            ELSE
            BEGIN
                UPDATE fields
                SET
                    field_name = @FieldName,
                    field_label = @FieldLabel,
                    active = @FieldActive,
                    created_by = @UserIdParam,
                    changed_at = SYSDATETIME()
                WHERE
                    id = @FieldId
                    AND (
                        field_name <> @FieldName
                        OR field_label <> @FieldLabel
                        OR active <> @FieldActive
                    );
            END;

            /* -------------------------------------------------------------
               import_field_options_and_values()
               ------------------------------------------------------------- */
            DECLARE @FieldOptionJson NVARCHAR(MAX);
            DECLARE @FieldOptionId UNIQUEIDENTIFIER;
            DECLARE @FieldOptionName NVARCHAR(256);
            DECLARE @FieldOptionActive BIT;
            DECLARE @FieldOptionValue NVARCHAR(MAX);
            DECLARE @FieldOptionAttributesJson NVARCHAR(MAX);
            DECLARE @ChildFormLabelEnabled BIT;

            DECLARE field_option_cursor CURSOR LOCAL FAST_FORWARD FOR
                SELECT value
                FROM OPENJSON(@FieldJson, '$.field_options')
                ORDER BY TRY_CONVERT(INT, [key]);

            OPEN field_option_cursor;
            FETCH NEXT FROM field_option_cursor INTO @FieldOptionJson;

            WHILE @@FETCH_STATUS = 0
            BEGIN
                SET @FieldOptionId = TRY_CONVERT(
                    UNIQUEIDENTIFIER,
                    JSON_VALUE(@FieldOptionJson, '$.id')
                );
                SET @FieldOptionName = JSON_VALUE(@FieldOptionJson, '$.option');

                IF @FieldOptionId IS NULL
                    THROW 51115, 'Field option is missing id.', 1;

                IF @FieldOptionName IS NULL OR LTRIM(RTRIM(@FieldOptionName)) = ''
                    THROW 51116, 'Field option is missing option name.', 1;

                IF UPPER(@FieldOptionName) = 'CHILD_FORMVALUE_LABEL'
                BEGIN
                    IF JSON_QUERY(@FieldOptionJson, '$.value') IS NULL
                        THROW 51117, 'CHILD_FORMVALUE_LABEL is missing its value object.', 1;

                    SET @ChildFormLabelEnabled = CASE
                        WHEN EXISTS (
                            SELECT 1
                            FROM OPENJSON(@FieldOptionJson, '$.value.active')
                        ) THEN 1
                        ELSE 0
                    END;

                    SET @FieldOptionValue = CASE
                        WHEN @ChildFormLabelEnabled = 1 THEN 'true'
                        ELSE 'false'
                    END;
                END
                ELSE
                BEGIN
                    SET @FieldOptionActive = COALESCE(
                        TRY_CONVERT(BIT, JSON_VALUE(@FieldOptionJson, '$.active')),
                        1
                    );
                    SET @FieldOptionValue = CASE
                        WHEN @FieldOptionActive = 1 THEN 'true'
                        ELSE 'false'
                    END;
                END;

                DECLARE @ExistingFieldOptionId UNIQUEIDENTIFIER;
                SET @ExistingFieldOptionId = NULL;
                SELECT TOP (1)
                    @ExistingFieldOptionId = fo.id
                FROM field_options AS fo
                WHERE
                    fo.option_name = LOWER(@FieldOptionName)
                    AND fo.active = 1;

                IF @ExistingFieldOptionId IS NULL
                BEGIN
                    INSERT INTO field_options (id, option_name, active, created_by)
                    VALUES (
                        @FieldOptionId,
                        LOWER(@FieldOptionName),
                        1,
                        @UserIdParam
                    );
                    SET @ExistingFieldOptionId = @FieldOptionId;
                END;

                /* Attributes belong to the shared option definition. Missing
                   attributes preserve existing rows; an explicit [] clears them. */
                SET @FieldOptionAttributesJson = JSON_QUERY(@FieldOptionJson, '$.attributes');
                IF EXISTS (
                    SELECT 1
                    FROM OPENJSON(@FieldOptionJson)
                    WHERE [key] = 'attributes' AND [type] <> 0
                )
                BEGIN
                    IF NOT EXISTS (
                        SELECT 1
                        FROM OPENJSON(@FieldOptionJson)
                        WHERE [key] = 'attributes' AND [type] = 4
                    )
                        THROW 51290, 'Field option attributes must be a JSON array.', 1;

                    IF EXISTS (
                        SELECT 1
                        FROM OPENJSON(@FieldOptionAttributesJson)
                        WHERE [type] <> 5
                    )
                        THROW 51291, 'Each field option attribute must be a JSON object.', 1;

                    IF EXISTS (
                        SELECT 1
                        FROM OPENJSON(@FieldOptionAttributesJson) AS attribute_item
                        WHERE NOT EXISTS (
                            SELECT 1
                            FROM OPENJSON(attribute_item.[value]) AS attribute_property
                            WHERE attribute_property.[key] = 'attribute'
                              AND attribute_property.[type] = 1
                        )
                    )
                        THROW 51292, 'Field option attribute object requires a string attribute property.', 1;

                    IF EXISTS (
                        SELECT 1
                        FROM OPENJSON(@FieldOptionAttributesJson) AS attribute_item
                        CROSS APPLY OPENJSON(attribute_item.[value]) AS attribute_property
                        WHERE attribute_property.[key] = 'id'
                          AND attribute_property.[type] <> 0
                          AND (attribute_property.[type] <> 1 OR TRY_CONVERT(UNIQUEIDENTIFIER, attribute_property.[value]) IS NULL)
                    )
                        THROW 51293, 'Field option attribute id must be a valid UUID when provided.', 1;

                    IF EXISTS (
                        SELECT 1
                        FROM OPENJSON(@FieldOptionAttributesJson) AS attribute_item
                        CROSS APPLY OPENJSON(attribute_item.[value]) AS attribute_property
                        WHERE attribute_property.[key] = 'active'
                          AND attribute_property.[type] <> 0
                          AND attribute_property.[type] <> 3
                    )
                        THROW 51294, 'Field option attribute active must be a JSON boolean when provided.', 1;

                    IF EXISTS (
                        SELECT 1
                        FROM OPENJSON(@FieldOptionAttributesJson) AS attribute_item
                        CROSS APPLY (VALUES (JSON_VALUE(attribute_item.[value], '$.attribute'))) AS attribute_value(option_attribute)
                        WHERE
                            DATALENGTH(CONVERT(VARCHAR(MAX), attribute_value.option_attribute)) > 256
                            OR DATALENGTH(CONVERT(NVARCHAR(MAX), CONVERT(VARCHAR(MAX), attribute_value.option_attribute))) <> DATALENGTH(attribute_value.option_attribute)
                            OR CONVERT(NVARCHAR(MAX), CONVERT(VARCHAR(MAX), attribute_value.option_attribute)) COLLATE Latin1_General_100_BIN2
                                <> attribute_value.option_attribute COLLATE Latin1_General_100_BIN2
                    )
                        THROW 51295, 'Field option attributes must be losslessly representable in VARCHAR(256).', 1;

                    DELETE FROM field_option_attributes
                    WHERE field_option_id = @ExistingFieldOptionId;

                    INSERT INTO field_option_attributes (
                        id,
                        field_option_id,
                        option_attribute,
                        active,
                        created_by
                    )
                    SELECT
                        COALESCE(TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(attribute_item.[value], '$.id')), NEWID()),
                        @ExistingFieldOptionId,
                        JSON_VALUE(attribute_item.[value], '$.attribute'),
                        CASE WHEN LOWER(JSON_VALUE(attribute_item.[value], '$.active')) = 'false' THEN CONVERT(BIT, 0)
                             ELSE CONVERT(BIT, 1) END,
                        @UserIdParam
                    FROM OPENJSON(@FieldOptionAttributesJson) AS attribute_item;
                END;

                IF NOT EXISTS (
                    SELECT 1
                    FROM field_field_options
                    WHERE
                        field_option_id = @ExistingFieldOptionId
                        AND field_id = @FieldId
                )
                BEGIN
                    INSERT INTO field_field_options (
                        field_option_id,
                        field_id,
                        active,
                        created_by
                    )
                    VALUES (
                        @ExistingFieldOptionId,
                        @FieldId,
                        1,
                        @UserIdParam
                    );
                END;

                IF @FieldOptionValue = 'false'
                BEGIN
                    UPDATE ffo
                    SET
                        ffo.active = 0,
                        ffo.created_by = @UserIdParam,
                        ffo.changed_at = SYSDATETIME()
                    FROM field_field_options AS ffo
                    WHERE
                        ffo.field_option_id = @ExistingFieldOptionId
                        AND ffo.field_id = @FieldId;
                END
                ELSE IF @FieldOptionValue = 'true'
                BEGIN
                    UPDATE ffo
                    SET
                        ffo.active = 1,
                        ffo.created_by = @UserIdParam,
                        ffo.changed_at = SYSDATETIME()
                    FROM field_field_options AS ffo
                    WHERE
                        ffo.field_option_id = @ExistingFieldOptionId
                        AND ffo.field_id = @FieldId;
                END;

                FETCH NEXT FROM field_option_cursor INTO @FieldOptionJson;
            END;

            CLOSE field_option_cursor;
            DEALLOCATE field_option_cursor;

            /* -------------------------------------------------------------
               import_enum_options()
               ------------------------------------------------------------- */
            IF @FieldType = 'ENUM'
            BEGIN
                DECLARE @EnumOptionJson NVARCHAR(MAX);
                DECLARE @EnumOptionId UNIQUEIDENTIFIER;
                DECLARE @EnumOption NVARCHAR(512);
                DECLARE @EnumPosition INT;
                DECLARE @EnumActive BIT;

                DECLARE enum_option_cursor CURSOR LOCAL FAST_FORWARD FOR
                    SELECT value
                    FROM OPENJSON(@FieldJson, '$.enum_options')
                    ORDER BY TRY_CONVERT(INT, [key]);

                OPEN enum_option_cursor;
                FETCH NEXT FROM enum_option_cursor INTO @EnumOptionJson;

                WHILE @@FETCH_STATUS = 0
                BEGIN
                    SET @EnumOptionId = TRY_CONVERT(
                        UNIQUEIDENTIFIER,
                        JSON_VALUE(@EnumOptionJson, '$.id')
                    );
                    SET @EnumOption = JSON_VALUE(@EnumOptionJson, '$.option');
                    SET @EnumPosition = TRY_CONVERT(INT, JSON_VALUE(@EnumOptionJson, '$.position'));
                    SET @EnumActive = COALESCE(
                        TRY_CONVERT(BIT, JSON_VALUE(@EnumOptionJson, '$.active')),
                        1
                    );

                    IF @EnumPosition IS NULL
                        THROW 51118, 'Enum option is missing position.', 1;

                    DECLARE @ExistingEnumOptionId UNIQUEIDENTIFIER;
                    SELECT TOP (1)
                        @ExistingEnumOptionId = eo.id
                    FROM enum_options AS eo
                    INNER JOIN form_fields AS ff
                        ON ff.form_id = @CurrentFormId
                        AND ff.field_id = eo.field_id
                        AND ff.active = 1
                    WHERE
                        eo.field_id = @FieldId
                        AND eo.active = 1
                        AND @IsRoot = @IsRoot
                        AND eo.id = @EnumOptionId;

                    SET @EnumOptionId = COALESCE(@ExistingEnumOptionId, @EnumOptionId, NEWID());

                    IF NOT EXISTS (
                        SELECT 1
                        FROM enum_options
                        WHERE
                            id = @EnumOptionId
                            AND field_id = @FieldId
                    )
                    BEGIN
                        INSERT INTO enum_options (
                            id,
                            field_id,
                            enum_option,
                            enum_position,
                            active,
                            created_by
                        )
                        VALUES (
                            @EnumOptionId,
                            @FieldId,
                            @EnumOption,
                            @EnumPosition,
                            @EnumActive,
                            @UserIdParam
                        );
                    END
                    ELSE
                    BEGIN
                        UPDATE enum_options
                        SET
                            enum_option = @EnumOption,
                            enum_position = @EnumPosition,
                            active = @EnumActive,
                            created_by = @UserIdParam,
                            changed_at = SYSDATETIME()
                        WHERE
                            id = @EnumOptionId
                            AND field_id = @FieldId
                            AND (
                                enum_option <> @EnumOption
                                OR enum_position <> @EnumPosition
                                OR active <> @EnumActive
                            );
                    END;

                    FETCH NEXT FROM enum_option_cursor INTO @EnumOptionJson;
                END;

                CLOSE enum_option_cursor;
                DEALLOCATE enum_option_cursor;
            END;

            IF @FieldType = 'FORM'
               AND JSON_QUERY(@FieldJson, '$.child_forms') IS NOT NULL
               AND EXISTS (SELECT 1 FROM OPENJSON(@FieldJson, '$.child_forms'))
            BEGIN
                SET @NextTaskId += 1;
                DECLARE @FieldPostTaskId BIGINT = @NextTaskId;

                INSERT INTO @TaskStack (
                    task_id, task_type, form_json, field_json,
                    current_form_id, parent_form_id, inherited_parent_form_value_id,
                    pivot_field_id, is_root, prepared, field_ordinal, field_id,
                    child_index, related_task_id
                )
                VALUES (
                    @FieldPostTaskId, 3, NULL, @FieldJson,
                    @CurrentFormId, @ParentFormIdForTask,
                    TRY_CONVERT(UNIQUEIDENTIFIER, @InheritedParentFormValueId),
                    @PivotFieldIdForTask, @IsRoot, 1, @FieldOrdinal, @FieldId, NULL, NULL
                );

                SET @NextTaskId += 1;
                INSERT INTO @TaskStack (
                    task_id, task_type, form_json, field_json,
                    current_form_id, parent_form_id, inherited_parent_form_value_id,
                    pivot_field_id, is_root, prepared, field_ordinal, field_id,
                    child_index, related_task_id
                )
                VALUES (
                    @NextTaskId, 5, NULL, @FieldJson,
                    @CurrentFormId, @ParentFormIdForTask,
                    TRY_CONVERT(UNIQUEIDENTIFIER, @InheritedParentFormValueId),
                    @FieldId, @IsRoot, 1, NULL, @FieldId, 0, @FieldPostTaskId
                );
            END
            ELSE
            BEGIN
                SET @NextTaskId += 1;
                INSERT INTO @TaskStack (
                    task_id, task_type, form_json, field_json,
                    current_form_id, parent_form_id, inherited_parent_form_value_id,
                    pivot_field_id, is_root, prepared, field_ordinal, field_id,
                    child_index, related_task_id
                )
                VALUES (
                    @NextTaskId, 3, NULL, @FieldJson,
                    @CurrentFormId, @ParentFormIdForTask,
                    TRY_CONVERT(UNIQUEIDENTIFIER, @InheritedParentFormValueId),
                    @PivotFieldIdForTask, @IsRoot, 1, @FieldOrdinal, @FieldId, NULL, NULL
                );
            END;
        END

        /* =============================================================
           TASK 5: upsert one child form + form_form_fields, then recurse
           ============================================================= */
        ELSE IF @TaskType = 5
        BEGIN
            DECLARE @ChildFormJson NVARCHAR(MAX);
            DECLARE @ChildFormName NVARCHAR(512);
            DECLARE @ChildFormId UNIQUEIDENTIFIER;
            DECLARE @ChildFormLabel NVARCHAR(512);
            DECLARE @ChildFormActive BIT;
            DECLARE @ChildFormCount INT;

            SET @ChildFormJson = JSON_QUERY(
                @TaskFieldJson,
                CONCAT('$.child_forms[', CONVERT(NVARCHAR(20), @TaskChildIndex), ']')
            );

            IF @ChildFormJson IS NULL
                THROW 51219, 'Child form JSON could not be resolved.', 1;

            SET @ChildFormName = JSON_VALUE(@ChildFormJson, '$.form_name');
            SET @ChildFormLabel = COALESCE(
                JSON_VALUE(@ChildFormJson, '$.form_label'),
                @ChildFormName
            );
            SET @ChildFormActive = COALESCE(
                TRY_CONVERT(BIT, JSON_VALUE(@ChildFormJson, '$.active')),
                1
            );

            IF @ChildFormName IS NULL OR LTRIM(RTRIM(@ChildFormName)) = ''
                THROW 51220, 'Child form is missing form_name.', 1;

            SELECT TOP (1) @ChildFormId = f.id
            FROM forms AS f
            WHERE f.form_name = @ChildFormName
              AND f.active = 1;

            IF @ChildFormId IS NULL
            BEGIN
                SET @ChildFormId = COALESCE(
                    TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@ChildFormJson, '$.form_id')),
                    NEWID()
                );
            END;

            IF NOT EXISTS (SELECT 1 FROM forms WHERE id = @ChildFormId)
            BEGIN
                INSERT INTO forms (id, form_name, form_label, active, created_by)
                VALUES (@ChildFormId, @ChildFormName, @ChildFormLabel, @ChildFormActive, @UserIdParam);
            END
            ELSE
            BEGIN
                UPDATE forms
                SET
                    form_name = @ChildFormName,
                    form_label = @ChildFormLabel,
                    active = @ChildFormActive,
                    created_by = @UserIdParam,
                    changed_at = SYSDATETIME()
                WHERE id = @ChildFormId
                  AND (
                      form_name <> @ChildFormName
                      OR form_label <> @ChildFormLabel
                      OR active <> @ChildFormActive
                  );
            END;

            IF NOT EXISTS (
                SELECT 1
                FROM form_form_fields
                WHERE form_id = @ChildFormId
                  AND field_id = @TaskPivotFieldId
                  AND active = 1
            )
            BEGIN
                INSERT INTO form_form_fields (form_id, field_id, created_by, active)
                VALUES (@ChildFormId, @TaskPivotFieldId, @UserIdParam, 1);
            END
            ELSE
            BEGIN
                UPDATE form_form_fields
                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                WHERE form_id = @ChildFormId
                  AND field_id = @TaskPivotFieldId
                  AND active = 1;

                INSERT INTO form_form_fields (
                    id, form_id, field_id, created_by, active, created_at, changed_at
                )
                VALUES (
                    NEWID(), @ChildFormId, @TaskPivotFieldId, @UserIdParam, 1,
                    SYSDATETIME(), SYSDATETIME()
                );
            END;

            INSERT INTO @ChildFormLinks(field_post_task_id, ordinal, form_id)
            VALUES (@TaskRelatedTaskId, @TaskChildIndex, @ChildFormId);

            SET @ChildFormJson = JSON_MODIFY(
                @ChildFormJson,
                '$.form_id',
                CONVERT(NVARCHAR(36), @ChildFormId)
            );

            SELECT @ChildFormCount = COUNT(*)
            FROM OPENJSON(@TaskFieldJson, '$.child_forms');

            IF @TaskChildIndex + 1 < ISNULL(@ChildFormCount, 0)
            BEGIN
                SET @NextTaskId += 1;
                INSERT INTO @TaskStack (
                    task_id, task_type, form_json, field_json,
                    current_form_id, parent_form_id, inherited_parent_form_value_id,
                    pivot_field_id, is_root, prepared, field_ordinal, field_id,
                    child_index, related_task_id
                )
                VALUES (
                    @NextTaskId, 5, NULL, @TaskFieldJson,
                    @TaskCurrentFormId, @TaskParentFormId,
                    @TaskInheritedParentFormValueId,
                    @TaskPivotFieldId, 0, 1, NULL, @TaskFieldId,
                    @TaskChildIndex + 1, @TaskRelatedTaskId
                );
            END;

            SET @NextTaskId += 1;
            INSERT INTO @TaskStack (
                task_id, task_type, form_json, field_json,
                current_form_id, parent_form_id, inherited_parent_form_value_id,
                pivot_field_id, is_root, prepared, field_ordinal, field_id,
                child_index, related_task_id
            )
            VALUES (
                @NextTaskId, 1, @ChildFormJson, NULL,
                @ChildFormId, @TaskCurrentFormId,
                @TaskInheritedParentFormValueId,
                @TaskPivotFieldId, 0, 1, NULL, NULL, NULL, NULL
            );
        END

        /* =============================================================
           TASK 3: insert_form_field + apply_form_field_options
           ============================================================= */
        ELSE IF @TaskType = 3
        BEGIN
            SET @FieldJson = @TaskFieldJson;
            SET @CurrentFormId = @TaskCurrentFormId;
            SET @FieldId = @TaskFieldId;
            SET @FieldOrdinal = @TaskFieldOrdinal;

            DECLARE @ChildFormsThisField TABLE (
                ordinal INT NOT NULL,
                form_id UNIQUEIDENTIFIER NOT NULL
            );

            INSERT INTO @ChildFormsThisField (ordinal, form_id)
            SELECT ordinal, form_id
            FROM @ChildFormLinks
            WHERE field_post_task_id = @TaskId;

            
            IF NOT EXISTS (
                SELECT 1
                FROM form_fields
                WHERE
                    form_id = @CurrentFormId
                    AND field_id = @FieldId
            )
            BEGIN
                INSERT INTO form_fields (
                    form_id,
                    field_id,
                    field_position,
                    active,
                    created_by
                )
                VALUES (
                    @CurrentFormId,
                    @FieldId,
                    @FieldOrdinal,
                    @FieldActive,
                    @UserIdParam
                );
            END
            ELSE
            BEGIN
                UPDATE form_fields
                SET
                    field_position = @FieldOrdinal,
                    active = @FieldActive,
                    created_by = @UserIdParam,
                    changed_at = SYSDATETIME()
                WHERE
                    form_id = @CurrentFormId
                    AND field_id = @FieldId
                    AND (
                        field_position <> @FieldOrdinal
                        OR active <> @FieldActive
                    );
            END;

            IF JSON_QUERY(@FieldJson, '$.field_options') IS NOT NULL
               AND EXISTS (SELECT 1 FROM OPENJSON(@FieldJson, '$.field_options'))
            BEGIN
                DECLARE @FormFieldOptionJson NVARCHAR(MAX);
                DECLARE @FormFieldOptionName NVARCHAR(256);
                DECLARE @FormFieldOptionActive BIT;
                DECLARE @TargetChildFieldId UNIQUEIDENTIFIER;
                DECLARE @TargetChildFormId UNIQUEIDENTIFIER;
                DECLARE @OnOffValue BIT;

                DECLARE form_field_option_cursor CURSOR LOCAL FAST_FORWARD FOR
                    SELECT value
                    FROM OPENJSON(@FieldJson, '$.field_options')
                    ORDER BY TRY_CONVERT(INT, [key]);

                OPEN form_field_option_cursor;
                FETCH NEXT FROM form_field_option_cursor INTO @FormFieldOptionJson;

                WHILE @@FETCH_STATUS = 0
                BEGIN
                    SET @FormFieldOptionName = JSON_VALUE(
                        @FormFieldOptionJson,
                        '$.option'
                    );

                    IF UPPER(@FormFieldOptionName) = 'CHILD_FORMVALUE_LABEL'
                    BEGIN
                        DECLARE child_label_cursor CURSOR LOCAL FAST_FORWARD FOR
                            SELECT
                                TRY_CONVERT(UNIQUEIDENTIFIER, [value]),
                                CAST(1 AS BIT) AS active_value
                            FROM OPENJSON(@FormFieldOptionJson, '$.value.active')
                            UNION ALL
                            SELECT
                                TRY_CONVERT(UNIQUEIDENTIFIER, [value]),
                                CAST(0 AS BIT) AS active_value
                            FROM OPENJSON(@FormFieldOptionJson, '$.value.inactive');

                        OPEN child_label_cursor;
                        FETCH NEXT FROM child_label_cursor INTO @TargetChildFieldId, @OnOffValue;

                        WHILE @@FETCH_STATUS = 0
                        BEGIN
                            SET @TargetChildFormId = NULL;

                            SELECT TOP (1)
                                @TargetChildFormId = c.form_id
                            FROM @ChildFormsThisField AS c
                            INNER JOIN form_fields AS child_ff
                                ON child_ff.form_id = c.form_id
                                AND child_ff.field_id = @TargetChildFieldId
                                AND child_ff.active = 1
                            ORDER BY c.ordinal;

                            IF @TargetChildFormId IS NOT NULL
                            BEGIN
                                DECLARE @ChildTargetFormFieldId UNIQUEIDENTIFIER;
                                DECLARE @ChildOptionId UNIQUEIDENTIFIER;

                                SELECT TOP (1)
                                    @ChildTargetFormFieldId = ff.id
                                FROM form_fields AS ff
                                WHERE
                                    ff.form_id = @TargetChildFormId
                                    AND ff.field_id = @TargetChildFieldId
                                    AND ff.active = 1;

                                SELECT TOP (1)
                                    @ChildOptionId = fo.id
                                FROM field_options AS fo
                                WHERE
                                    fo.option_name = LOWER(@FormFieldOptionName)
                                    AND fo.active = 1;

                                IF @ChildTargetFormFieldId IS NOT NULL
                                   AND @ChildOptionId IS NOT NULL
                                BEGIN
                                    IF NOT EXISTS (
                                        SELECT 1
                                        FROM form_field_options
                                        WHERE
                                            field_option_id = @ChildOptionId
                                            AND form_field_id = @ChildTargetFormFieldId
                                    )
                                    BEGIN
                                        INSERT INTO form_field_options (
                                            form_field_id,
                                            field_option_id,
                                            active,
                                            created_by
                                        )
                                        VALUES (
                                            @ChildTargetFormFieldId,
                                            @ChildOptionId,
                                            1,
                                            @UserIdParam
                                        );
                                    END;

                                    UPDATE ffo
                                    SET
                                        ffo.active = @OnOffValue,
                                        ffo.created_by = @UserIdParam,
                                        ffo.changed_at = SYSDATETIME()
                                    FROM form_field_options AS ffo
                                    WHERE
                                        ffo.field_option_id = @ChildOptionId
                                        AND ffo.form_field_id = @ChildTargetFormFieldId;
                                END;
                            END;

                            FETCH NEXT FROM child_label_cursor INTO @TargetChildFieldId, @OnOffValue;
                        END;

                        CLOSE child_label_cursor;
                        DEALLOCATE child_label_cursor;
                    END
                    ELSE
                    BEGIN
                        SET @FormFieldOptionActive = COALESCE(
                            TRY_CONVERT(BIT, JSON_VALUE(@FormFieldOptionJson, '$.active')),
                            0
                        );

                        DECLARE @CurrentFormFieldOptionId UNIQUEIDENTIFIER;
                        SELECT TOP (1)
                            @CurrentFormFieldOptionId = fo.id
                        FROM field_options AS fo
                        WHERE
                            fo.option_name = LOWER(@FormFieldOptionName)
                            AND fo.active = 1;

                        DECLARE @CurrentFormFieldRowId UNIQUEIDENTIFIER;
                        SELECT TOP (1)
                            @CurrentFormFieldRowId = ff.id
                        FROM form_fields AS ff
                        WHERE
                            ff.form_id = @CurrentFormId
                            AND ff.field_id = @FieldId
                            AND ff.active = 1;

                        IF @CurrentFormFieldRowId IS NOT NULL
                           AND @CurrentFormFieldOptionId IS NOT NULL
                        BEGIN
                            IF NOT EXISTS (
                                SELECT 1
                                FROM form_field_options
                                WHERE
                                    field_option_id = @CurrentFormFieldOptionId
                                    AND form_field_id = @CurrentFormFieldRowId
                            )
                            BEGIN
                                INSERT INTO form_field_options (
                                    form_field_id,
                                    field_option_id,
                                    active,
                                    created_by
                                )
                                VALUES (
                                    @CurrentFormFieldRowId,
                                    @CurrentFormFieldOptionId,
                                    1,
                                    @UserIdParam
                                );
                            END;

                            UPDATE ffo
                            SET
                                ffo.active = @FormFieldOptionActive,
                                ffo.created_by = @UserIdParam,
                                ffo.changed_at = SYSDATETIME()
                            FROM form_field_options AS ffo
                            WHERE
                                ffo.field_option_id = @CurrentFormFieldOptionId
                                AND ffo.form_field_id = @CurrentFormFieldRowId;
                        END;
                    END;

                    FETCH NEXT FROM form_field_option_cursor INTO @FormFieldOptionJson;
                END;

                CLOSE form_field_option_cursor;
                DEALLOCATE form_field_option_cursor;
            END;
        END

        /* =============================================================
           TASK 4: exact insert_values() body
           ============================================================= */
        ELSE IF @TaskType = 4
        BEGIN
            SET @FormJson = @TaskFormJson;
            SET @CurrentFormId = @TaskCurrentFormId;
            SET @ParentFormIdForTask = @TaskParentFormId;
            SET @InheritedParentFormValueId = CONVERT(NVARCHAR(36), @TaskInheritedParentFormValueId);
            SET @PivotFieldIdForTask = @TaskPivotFieldId;
            SET @IsRoot = @TaskIsRoot;
            SET @ParentFormId = @TaskParentFormId;
            SET @PivotFieldId = @TaskPivotFieldId;

            DECLARE @ChildFormValueId UNIQUEIDENTIFIER = TRY_CONVERT(
                UNIQUEIDENTIFIER,
                JSON_VALUE(@FormJson, '$.form_value_id')
            );
            DECLARE @ExplicitParentFormValueId UNIQUEIDENTIFIER = TRY_CONVERT(
                UNIQUEIDENTIFIER,
                JSON_VALUE(@FormJson, '$.parent_form_value_id')
            );

            DECLARE @EffectiveParentFormValueId UNIQUEIDENTIFIER =
                CASE
                    WHEN @IsRoot = 1 THEN @InheritedParentFormValueId
                    ELSE COALESCE(@ExplicitParentFormValueId, @InheritedParentFormValueId)
                END;
            DECLARE @ActiveFormValueId UNIQUEIDENTIFIER = COALESCE(
                @ChildFormValueId,
                @EffectiveParentFormValueId
            );

            IF @ChildFormValueId IS NOT NULL
            BEGIN
                IF @ParentFormId IS NULL
                    THROW 51120, 'Missing pivot parent form ID for recursive form value.', 1;

                IF @PivotFieldId IS NULL
                    THROW 51121, 'Missing pivot field ID for recursive form value.', 1;

                IF NOT EXISTS (
                    SELECT 1
                    FROM form_values
                    WHERE
                        id = @EffectiveParentFormValueId
                        AND process_value_id = @ProcessValueIdParam
                        AND form_id = @ParentFormId
                        AND patient_id = @PatientIdParam
                        AND active = 1
                )
                BEGIN
                    INSERT INTO form_values (
                        id,
                        process_value_id,
                        form_id,
                        patient_id,
                        created_by,
                        active
                    )
                    VALUES (
                        @EffectiveParentFormValueId,
                        @ProcessValueIdParam,
                        @ParentFormId,
                        @PatientIdParam,
                        @UserIdParam,
                        1
                    );
                END;

                DECLARE @ConfirmedParentFormId UNIQUEIDENTIFIER;
                SELECT TOP (1)
                    @ConfirmedParentFormId = fv.form_id
                FROM form_values AS fv
                WHERE
                    fv.id = @EffectiveParentFormValueId
                    AND fv.active = 1;

                IF @ConfirmedParentFormId IS NULL
                    THROW 51122, 'Parent form value is not active.', 1;

                IF @ConfirmedParentFormId <> @ParentFormId
                    THROW 51123, 'Parent form value belongs to a different form.', 1;

                IF NOT EXISTS (
                    SELECT 1
                    FROM form_values
                    WHERE
                        id = @ChildFormValueId
                        AND process_value_id = @ProcessValueIdParam
                        AND form_id = @CurrentFormId
                        AND patient_id = @PatientIdParam
                        AND active = 1
                )
                BEGIN
                    INSERT INTO form_values (
                        id,
                        process_value_id,
                        form_id,
                        patient_id,
                        created_by,
                        active
                    )
                    VALUES (
                        @ChildFormValueId,
                        @ProcessValueIdParam,
                        @CurrentFormId,
                        @PatientIdParam,
                        @UserIdParam,
                        1
                    );
                END;

                IF EXISTS (
                    SELECT 1
                    FROM form_values
                    WHERE id = @EffectiveParentFormValueId AND active = 1
                )
                AND EXISTS (
                    SELECT 1
                    FROM form_values
                    WHERE id = @ChildFormValueId AND active = 1
                )
                BEGIN
                    IF NOT EXISTS (
                        SELECT 1
                        FROM form_form_values
                        WHERE
                            form_value_id = @EffectiveParentFormValueId
                            AND child_form_value_id = @ChildFormValueId
                            AND field_id = @PivotFieldId
                            AND active = 1
                    )
                    BEGIN
                        INSERT INTO form_form_values (
                            form_value_id,
                            child_form_value_id,
                            field_id,
                            created_by,
                            active
                        )
                        VALUES (
                            @EffectiveParentFormValueId,
                            @ChildFormValueId,
                            @PivotFieldId,
                            @UserIdParam,
                            1
                        );
                    END
                    ELSE
                    BEGIN
                        UPDATE form_form_values
                        SET
                            active = 0,
                            created_by = @UserIdParam,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @EffectiveParentFormValueId
                            AND child_form_value_id = @ChildFormValueId
                            AND field_id = @PivotFieldId
                            AND active = 1;

                        INSERT INTO form_form_values (
                            id,
                            form_value_id,
                            child_form_value_id,
                            field_id,
                            created_by,
                            active,
                            created_at,
                            changed_at
                        )
                        VALUES (
                            NEWID(),
                            @EffectiveParentFormValueId,
                            @ChildFormValueId,
                            @PivotFieldId,
                            @UserIdParam,
                            1,
                            SYSDATETIME(),
                            SYSDATETIME()
                        );
                    END;
                END;
            END;

            IF @ActiveFormValueId IS NULL
                THROW 51124, 'No active form value available for recursive field values.', 1;

            DECLARE @ValueFieldId UNIQUEIDENTIFIER;
            DECLARE @ValueFieldType NVARCHAR(64);
            DECLARE @ValueFieldJson NVARCHAR(MAX);
            DECLARE @ValueFieldValue NVARCHAR(MAX);
            DECLARE @ValueFieldValueType INT;
            DECLARE @UniqueConflict BIT;

            DECLARE value_cursor CURSOR LOCAL FAST_FORWARD FOR
                SELECT value
                FROM OPENJSON(@FormJson, '$.form_fields')
                ORDER BY TRY_CONVERT(INT, [key]);

            OPEN value_cursor;
            FETCH NEXT FROM value_cursor INTO @ValueFieldJson;

            WHILE @@FETCH_STATUS = 0
            BEGIN
                SET @ValueFieldId = TRY_CONVERT(
                    UNIQUEIDENTIFIER,
                    JSON_VALUE(@ValueFieldJson, '$.field_id')
                );
                SET @ValueFieldType = UPPER(
                    COALESCE(JSON_VALUE(@ValueFieldJson, '$.field_type'), '')
                );
                SET @ValueFieldValue = JSON_VALUE(@ValueFieldJson, '$.field_value');
                SET @ValueFieldValueType = NULL;

                SELECT TOP (1)
                    @ValueFieldValueType = [type]
                FROM OPENJSON(@ValueFieldJson)
                WHERE [key] = 'field_value';

                IF @ValueFieldId IS NOT NULL
                BEGIN
                    SET @UniqueConflict = 0;

                    IF EXISTS (
                        SELECT 1
                        FROM OPENJSON(@ValueFieldJson, '$.field_options') AS fo
                        WHERE LOWER(JSON_VALUE(fo.value, '$.option')) = 'uniquefieldvalue'
                    )
                    AND @ValueFieldValueType IS NOT NULL
                    AND @ValueFieldValueType <> 0
                    AND NOT (
                        @ValueFieldType = 'STR'
                        AND LTRIM(RTRIM(COALESCE(@ValueFieldValue, ''))) = ''
                    )
                    BEGIN
                        IF @ValueFieldType = 'ENUM'
                        BEGIN
                            IF EXISTS (
                                SELECT 1
                                FROM enum_values AS ev
                                INNER JOIN form_values AS fv
                                    ON fv.id = ev.form_value_id
                                INNER JOIN form_fields AS ff
                                    ON ff.form_id = fv.form_id
                                    AND ff.field_id = @ValueFieldId
                                    AND ff.active = 1
                                WHERE
                                    fv.form_id = @CurrentFormId
                                    AND fv.active = 1
                                    AND ev.active = 1
                                    AND ev.form_value_id <> @ActiveFormValueId
                                    AND CONVERT(NVARCHAR(36), ev.enum_id) = @ValueFieldValue
                            )
                                SET @UniqueConflict = 1;
                        END
                        ELSE IF @ValueFieldType = 'STR'
                        BEGIN
                            IF EXISTS (
                                SELECT 1
                                FROM text_values AS tv
                                INNER JOIN form_values AS fv
                                    ON fv.id = tv.form_value_id
                                INNER JOIN form_fields AS ff
                                    ON ff.form_id = fv.form_id
                                    AND ff.field_id = @ValueFieldId
                                    AND ff.active = 1
                                WHERE
                                    fv.form_id = @CurrentFormId
                                    AND fv.active = 1
                                    AND tv.active = 1
                                    AND tv.form_value_id <> @ActiveFormValueId
                                    AND tv.[value] = @ValueFieldValue
                            )
                                SET @UniqueConflict = 1;
                        END
                        ELSE IF @ValueFieldType = 'BOOL'
                        BEGIN
                            DECLARE @UniqueBool BIT = CASE
                                WHEN LOWER(@ValueFieldValue) = 'true' THEN 1
                                WHEN LOWER(@ValueFieldValue) = 'false' THEN 0
                                ELSE NULL
                            END;

                            IF @UniqueBool IS NOT NULL
                            AND EXISTS (
                                SELECT 1
                                FROM boolean_values AS bv
                                INNER JOIN form_values AS fv
                                    ON fv.id = bv.form_value_id
                                INNER JOIN form_fields AS ff
                                    ON ff.form_id = fv.form_id
                                    AND ff.field_id = @ValueFieldId
                                    AND ff.active = 1
                                WHERE
                                    fv.form_id = @CurrentFormId
                                    AND fv.active = 1
                                    AND bv.active = 1
                                    AND bv.form_value_id <> @ActiveFormValueId
                                    AND bv.[value] = @UniqueBool
                            )
                                SET @UniqueConflict = 1;
                        END
                        ELSE IF @ValueFieldType = 'INTEGER'
                        BEGIN
                            DECLARE @UniqueInteger BIGINT = TRY_CONVERT(BIGINT, @ValueFieldValue);

                            IF @UniqueInteger IS NOT NULL
                            AND EXISTS (
                                SELECT 1
                                FROM number_values AS nv
                                INNER JOIN form_values AS fv
                                    ON fv.id = nv.form_value_id
                                INNER JOIN form_fields AS ff
                                    ON ff.form_id = fv.form_id
                                    AND ff.field_id = @ValueFieldId
                                    AND ff.active = 1
                                WHERE
                                    fv.form_id = @CurrentFormId
                                    AND fv.active = 1
                                    AND nv.active = 1
                                    AND nv.form_value_id <> @ActiveFormValueId
                                    AND nv.[value] = @UniqueInteger
                            )
                                SET @UniqueConflict = 1;
                        END
                        ELSE IF @ValueFieldType = 'FLOAT'
                        BEGIN
                            DECLARE @UniqueFloat FLOAT = TRY_CONVERT(FLOAT, @ValueFieldValue);

                            IF @UniqueFloat IS NOT NULL
                            AND EXISTS (
                                SELECT 1
                                FROM number_values AS nv
                                INNER JOIN form_values AS fv
                                    ON fv.id = nv.form_value_id
                                INNER JOIN form_fields AS ff
                                    ON ff.form_id = fv.form_id
                                    AND ff.field_id = @ValueFieldId
                                    AND ff.active = 1
                                WHERE
                                    fv.form_id = @CurrentFormId
                                    AND fv.active = 1
                                    AND nv.active = 1
                                    AND nv.form_value_id <> @ActiveFormValueId
                                    AND nv.[value] = @UniqueFloat
                            )
                                SET @UniqueConflict = 1;
                        END
                        ELSE IF @ValueFieldType = 'DATE'
                        BEGIN
                            IF EXISTS (
                                SELECT 1
                                FROM datetime_values AS dv
                                INNER JOIN form_values AS fv
                                    ON fv.id = dv.form_value_id
                                INNER JOIN form_fields AS ff
                                    ON ff.form_id = fv.form_id
                                    AND ff.field_id = @ValueFieldId
                                    AND ff.active = 1
                                WHERE
                                    fv.form_id = @CurrentFormId
                                    AND fv.active = 1
                                    AND dv.active = 1
                                    AND dv.form_value_id <> @ActiveFormValueId
                                    AND CONVERT(NVARCHAR(10), dv.[start], 121) = @ValueFieldValue
                            )
                                SET @UniqueConflict = 1;
                        END;
                    END;

                    IF @UniqueConflict = 1
                        THROW 51125, 'The submitted field value violates UNIQUE_FIELDVALUE.', 1;

                    IF @ValueFieldType = 'ENUM'
                    BEGIN
                        IF @ValueFieldValueType = 1
                        BEGIN
                            DECLARE @ChangedEnumId UNIQUEIDENTIFIER;
                            DECLARE @SavedEnumId UNIQUEIDENTIFIER;

                            SELECT TOP (1)
                                @ChangedEnumId = eo.id
                            FROM enum_options AS eo
                            WHERE
                                eo.field_id = @ValueFieldId
                                AND eo.id = TRY_CONVERT(UNIQUEIDENTIFIER, @ValueFieldValue)
                                AND eo.active = 1;

                            SELECT TOP (1)
                                @SavedEnumId = ev.enum_id
                            FROM enum_values AS ev
                            INNER JOIN enum_options AS eo
                                ON eo.id = ev.enum_id
                                AND eo.active = 1
                            WHERE
                                ev.form_value_id = @ActiveFormValueId
                                AND eo.field_id = @ValueFieldId
                                AND ev.active = 1;

                            IF @SavedEnumId IS NULL AND @ChangedEnumId IS NOT NULL
                            BEGIN
                                INSERT INTO enum_values (
                                    form_value_id,
                                    enum_id,
                                    created_by,
                                    active
                                )
                                VALUES (
                                    @ActiveFormValueId,
                                    @ChangedEnumId,
                                    @UserIdParam,
                                    1
                                );
                            END
                            ELSE IF @SavedEnumId <> @ChangedEnumId
                            BEGIN
                                UPDATE enum_values
                                SET
                                    active = 0,
                                    created_by = @UserIdParam,
                                    changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND enum_id = @SavedEnumId
                                    AND active = 1;

                                INSERT INTO enum_values (
                                    id,
                                    form_value_id,
                                    enum_id,
                                    created_by,
                                    active,
                                    created_at,
                                    changed_at
                                )
                                VALUES (
                                    NEWID(),
                                    @ActiveFormValueId,
                                    @ChangedEnumId,
                                    @UserIdParam,
                                    1,
                                    SYSDATETIME(),
                                    SYSDATETIME()
                                );
                            END;
                        END
                        ELSE IF @ValueFieldValueType = 0 OR @ValueFieldValueType IS NULL
                        BEGIN
                            IF EXISTS (
                                SELECT 1
                                FROM form_values
                                WHERE id = @ActiveFormValueId AND active = 1
                            )
                            BEGIN
                                DECLARE @ExistingEnumId UNIQUEIDENTIFIER;
                                SELECT TOP (1)
                                    @ExistingEnumId = ev.enum_id
                                FROM enum_values AS ev
                                INNER JOIN enum_options AS eo
                                    ON eo.id = ev.enum_id
                                    AND eo.active = 1
                                WHERE
                                    ev.form_value_id = @ActiveFormValueId
                                    AND eo.field_id = @ValueFieldId
                                    AND ev.active = 1;

                                UPDATE enum_values
                                SET
                                    active = 0,
                                    created_by = @UserIdParam,
                                    changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND enum_id = @ExistingEnumId
                                    AND active = 1;
                            END;
                        END;
                    END
                    ELSE IF @ValueFieldType = 'STR'
                    BEGIN
                        IF @ValueFieldValueType = 0
                        OR @ValueFieldValueType IS NULL
                        OR LTRIM(RTRIM(COALESCE(@ValueFieldValue, ''))) = ''
                        BEGIN
                            IF EXISTS (
                                SELECT 1 FROM form_values WHERE id = @ActiveFormValueId AND active = 1
                            )
                            BEGIN
                                UPDATE text_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;
                            END;
                        END
                        ELSE IF @ValueFieldValueType = 1
                        BEGIN
                            DECLARE @ExistingTextValue NVARCHAR(MAX);
                            SELECT TOP (1)
                                @ExistingTextValue = tv.[value]
                            FROM text_values AS tv
                            WHERE
                                tv.form_value_id = @ActiveFormValueId
                                AND tv.field_id = @ValueFieldId
                                AND tv.active = 1;

                            IF @ExistingTextValue IS NULL
                            BEGIN
                                INSERT INTO text_values (
                                    form_value_id, field_id, [value], created_by, active
                                )
                                VALUES (
                                    @ActiveFormValueId, @ValueFieldId, @ValueFieldValue, @UserIdParam, 1
                                );
                            END
                            ELSE IF @ExistingTextValue <> @ValueFieldValue
                            BEGIN
                                UPDATE text_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;

                                INSERT INTO text_values (
                                    id, form_value_id, field_id, [value], created_by,
                                    active, created_at, changed_at
                                )
                                VALUES (
                                    NEWID(), @ActiveFormValueId, @ValueFieldId, @ValueFieldValue,
                                    @UserIdParam, 1, SYSDATETIME(), SYSDATETIME()
                                );
                            END;
                        END
                        ELSE
                        BEGIN
                            THROW 51126, 'String field value has an invalid JSON type.', 1;
                        END;
                    END
                    ELSE IF @ValueFieldType = 'DATE'
                    BEGIN
                        IF @ValueFieldValueType = 0 OR @ValueFieldValueType IS NULL
                        BEGIN
                            IF EXISTS (
                                SELECT 1 FROM form_values WHERE id = @ActiveFormValueId AND active = 1
                            )
                            BEGIN
                                UPDATE datetime_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;
                            END;
                        END
                        ELSE IF @ValueFieldValueType = 1
                        BEGIN
                            DECLARE @DateValue DATE;
                            SET @DateValue = TRY_CONVERT(DATE, @ValueFieldValue, 23);

                            IF @DateValue IS NULL
                                THROW 51127, 'Date field value must use YYYY-MM-DD.', 1;

                            DECLARE @ExistingDateTimeValue DATETIME;
                            SELECT TOP (1)
                                @ExistingDateTimeValue = dv.[start]
                            FROM datetime_values AS dv
                            WHERE
                                dv.form_value_id = @ActiveFormValueId
                                AND dv.field_id = @ValueFieldId
                                AND dv.active = 1;

                            IF @ExistingDateTimeValue IS NULL
                            BEGIN
                                INSERT INTO datetime_values (
                                    form_value_id, field_id, [start], created_by, active
                                )
                                VALUES (
                                    @ActiveFormValueId, @ValueFieldId, @DateValue, @UserIdParam, 1
                                );
                            END
                            ELSE IF CONVERT(DATE, @ExistingDateTimeValue) <> @DateValue
                            BEGIN
                                UPDATE datetime_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;

                                INSERT INTO datetime_values (
                                    id, form_value_id, field_id, [start], created_by,
                                    active, created_at, changed_at
                                )
                                VALUES (
                                    NEWID(), @ActiveFormValueId, @ValueFieldId, @DateValue,
                                    @UserIdParam, 1, SYSDATETIME(), SYSDATETIME()
                                );
                            END;
                        END
                        ELSE
                        BEGIN
                            THROW 51128, 'Date field value has an invalid JSON type.', 1;
                        END;
                    END
                    ELSE IF @ValueFieldType = 'DATETIME'
                    BEGIN
                        IF @ValueFieldValueType = 0 OR @ValueFieldValueType IS NULL
                        BEGIN
                            IF EXISTS (
                                SELECT 1 FROM form_values WHERE id = @ActiveFormValueId AND active = 1
                            )
                            BEGIN
                                UPDATE datetime_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;
                            END;
                        END
                        ELSE IF @ValueFieldValueType = 1
                        BEGIN
                            IF LEN(@ValueFieldValue) <> 16
                                THROW 51129, 'Datetime field value must use YYYY-MM-DDTHH:MM.', 1;

                            DECLARE @DatetimeValue DATETIME;
                            SET @DatetimeValue = TRY_CONVERT(DATETIME, @ValueFieldValue, 126);

                            IF @DatetimeValue IS NULL
                                THROW 51130, 'Datetime field value has an invalid format.', 1;

                            DECLARE @ExistingDatetimeValue2 DATETIME;
                            SELECT TOP (1)
                                @ExistingDatetimeValue2 = dv.[start]
                            FROM datetime_values AS dv
                            WHERE
                                dv.form_value_id = @ActiveFormValueId
                                AND dv.field_id = @ValueFieldId
                                AND dv.active = 1;

                            IF @ExistingDatetimeValue2 IS NULL
                            BEGIN
                                INSERT INTO datetime_values (
                                    form_value_id, field_id, [start], created_by, active
                                )
                                VALUES (
                                    @ActiveFormValueId, @ValueFieldId, @DatetimeValue, @UserIdParam, 1
                                );
                            END
                            ELSE IF @ExistingDatetimeValue2 <> @DatetimeValue
                            BEGIN
                                UPDATE datetime_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;

                                INSERT INTO datetime_values (
                                    id, form_value_id, field_id, [start], created_by,
                                    active, created_at, changed_at
                                )
                                VALUES (
                                    NEWID(), @ActiveFormValueId, @ValueFieldId, @DatetimeValue,
                                    @UserIdParam, 1, SYSDATETIME(), SYSDATETIME()
                                );
                            END;
                        END
                        ELSE
                        BEGIN
                            THROW 51131, 'Datetime field value has an invalid JSON type.', 1;
                        END;
                    END
                    ELSE IF @ValueFieldType = 'BOOL'
                    BEGIN
                        IF @ValueFieldValueType = 0 OR @ValueFieldValueType IS NULL
                        BEGIN
                            IF EXISTS (
                                SELECT 1 FROM form_values WHERE id = @ActiveFormValueId AND active = 1
                            )
                            BEGIN
                                UPDATE boolean_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;
                            END;
                        END
                        ELSE IF @ValueFieldValueType = 3
                        BEGIN
                            DECLARE @BoolValue BIT = CASE
                                WHEN LOWER(@ValueFieldValue) = 'true' THEN 1
                                WHEN LOWER(@ValueFieldValue) = 'false' THEN 0
                                ELSE NULL
                            END;

                            IF @BoolValue IS NOT NULL
                            BEGIN
                                DECLARE @ExistingBoolValue BIT;
                                SELECT TOP (1)
                                    @ExistingBoolValue = bv.[value]
                                FROM boolean_values AS bv
                                WHERE
                                    bv.form_value_id = @ActiveFormValueId
                                    AND bv.field_id = @ValueFieldId
                                    AND bv.active = 1;

                                IF @ExistingBoolValue IS NULL
                                BEGIN
                                    INSERT INTO boolean_values (
                                        form_value_id, field_id, [value], created_by, active
                                    )
                                    VALUES (
                                        @ActiveFormValueId, @ValueFieldId, @BoolValue, @UserIdParam, 1
                                    );
                                END
                                ELSE IF @ExistingBoolValue <> @BoolValue
                                BEGIN
                                    UPDATE boolean_values
                                    SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                    WHERE
                                        form_value_id = @ActiveFormValueId
                                        AND field_id = @ValueFieldId
                                        AND active = 1;

                                    INSERT INTO boolean_values (
                                        id, form_value_id, field_id, [value], created_by,
                                        active, created_at, changed_at
                                    )
                                    VALUES (
                                        NEWID(), @ActiveFormValueId, @ValueFieldId, @BoolValue,
                                        @UserIdParam, 1, SYSDATETIME(), SYSDATETIME()
                                    );
                                END;
                            END;
                        END;
                    END
                    ELSE IF @ValueFieldType = 'INTEGER'
                    BEGIN
                        IF @ValueFieldValueType = 0 OR @ValueFieldValueType IS NULL
                        BEGIN
                            IF EXISTS (
                                SELECT 1 FROM form_values WHERE id = @ActiveFormValueId AND active = 1
                            )
                            BEGIN
                                UPDATE number_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;
                            END;
                        END
                        ELSE IF @ValueFieldValueType = 2
                        BEGIN
                            DECLARE @IntegerValue BIGINT = TRY_CONVERT(BIGINT, @ValueFieldValue);
                            DECLARE @IntegerDecimal DECIMAL(38, 10) = TRY_CONVERT(DECIMAL(38, 10), @ValueFieldValue);

                            IF @IntegerValue IS NULL
                            OR @IntegerDecimal IS NULL
                            OR @IntegerDecimal <> CONVERT(DECIMAL(38, 10), @IntegerValue)
                                THROW 51132, 'Integer field value is invalid.', 1;

                            DECLARE @ExistingNumberValue FLOAT;
                            SELECT TOP (1)
                                @ExistingNumberValue = nv.[value]
                            FROM number_values AS nv
                            WHERE
                                nv.form_value_id = @ActiveFormValueId
                                AND nv.field_id = @ValueFieldId
                                AND nv.active = 1;

                            IF @ExistingNumberValue IS NULL
                            BEGIN
                                INSERT INTO number_values (
                                    form_value_id, field_id, [value], created_by, active
                                )
                                VALUES (
                                    @ActiveFormValueId, @ValueFieldId, @IntegerValue, @UserIdParam, 1
                                );
                            END
                            ELSE IF @ExistingNumberValue <> @IntegerValue
                            BEGIN
                                UPDATE number_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;

                                INSERT INTO number_values (
                                    id, form_value_id, field_id, [value], created_by,
                                    active, created_at, changed_at
                                )
                                VALUES (
                                    NEWID(), @ActiveFormValueId, @ValueFieldId, @IntegerValue,
                                    @UserIdParam, 1, SYSDATETIME(), SYSDATETIME()
                                );
                            END;
                        END
                        ELSE
                        BEGIN
                            THROW 51133, 'Integer field value has an invalid JSON type.', 1;
                        END;
                    END
                    ELSE IF @ValueFieldType = 'FLOAT'
                    BEGIN
                        IF @ValueFieldValueType = 0 OR @ValueFieldValueType IS NULL
                        BEGIN
                            IF EXISTS (
                                SELECT 1 FROM form_values WHERE id = @ActiveFormValueId AND active = 1
                            )
                            BEGIN
                                UPDATE number_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;
                            END;
                        END
                        ELSE IF @ValueFieldValueType = 2
                        BEGIN
                            DECLARE @FloatValue FLOAT = TRY_CONVERT(FLOAT, @ValueFieldValue);

                            IF @FloatValue IS NULL
                                THROW 51134, 'Float field value is invalid.', 1;

                            DECLARE @ExistingFloatValue FLOAT;
                            SELECT TOP (1)
                                @ExistingFloatValue = nv.[value]
                            FROM number_values AS nv
                            WHERE
                                nv.form_value_id = @ActiveFormValueId
                                AND nv.field_id = @ValueFieldId
                                AND nv.active = 1;

                            IF @ExistingFloatValue IS NULL
                            BEGIN
                                INSERT INTO number_values (
                                    form_value_id, field_id, [value], created_by, active
                                )
                                VALUES (
                                    @ActiveFormValueId, @ValueFieldId, @FloatValue, @UserIdParam, 1
                                );
                            END
                            ELSE IF @ExistingFloatValue <> @FloatValue
                            BEGIN
                                UPDATE number_values
                                SET active = 0, created_by = @UserIdParam, changed_at = SYSDATETIME()
                                WHERE
                                    form_value_id = @ActiveFormValueId
                                    AND field_id = @ValueFieldId
                                    AND active = 1;

                                INSERT INTO number_values (
                                    id, form_value_id, field_id, [value], created_by,
                                    active, created_at, changed_at
                                )
                                VALUES (
                                    NEWID(), @ActiveFormValueId, @ValueFieldId, @FloatValue,
                                    @UserIdParam, 1, SYSDATETIME(), SYSDATETIME()
                                );
                            END;
                        END
                        ELSE
                        BEGIN
                            THROW 51135, 'Float field value has an invalid JSON type.', 1;
                        END;
                    END;
                END;

                FETCH NEXT FROM value_cursor INTO @ValueFieldJson;
            END;

            CLOSE value_cursor;
            DEALLOCATE value_cursor;
        END;
    END;
END TRY
BEGIN CATCH
    THROW;
END CATCH;
