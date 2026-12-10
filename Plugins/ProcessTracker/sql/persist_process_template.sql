/*
 * ProcessTracker -> MolgenDB ProcessTemplateImporter migration.
 *
 * This batch intentionally mirrors the legacy
 * Transformation::Write::DBImport::ProcessTemplate flow:
 *
 *   LoadProcessTemplates
 *     -> insert_or_update_process
 *     -> insert_forms_for_process
 *        -> upsert_form
 *        -> insert process_forms
 *        -> insert_fields
 *           -> field / field options / enum options
 *           -> FORM child forms recursively
 *              -> upsert child form
 *              -> form_form_fields(child_form, parent_FORM_field)
 *              -> insert_fields(child)
 *           -> form_fields
 *           -> apply_form_field_options
 *
 * Parameters:
 *   @p1 = authenticated username
 *   @p2 = JSON array containing Vec<Process>
 *
 * There is deliberately no stored procedure, no dynamic SQL and no explicit
 * COMMIT/ROLLBACK. GenericDatabase owns the surrounding transaction.
 */
SET NOCOUNT ON;
SET XACT_ABORT ON;

BEGIN TRY
    DECLARE @username NVARCHAR(256) = @p1;
    DECLARE @templatesJson NVARCHAR(MAX) = @p2;
    DECLARE @userId UNIQUEIDENTIFIER;
    DECLARE @processIndex INT;
    DECLARE @processJson NVARCHAR(MAX);
    DECLARE @processName NVARCHAR(255);
    DECLARE @processIdRaw NVARCHAR(128);
    DECLARE @inputProcessId UNIQUEIDENTIFIER;
    DECLARE @effectiveProcessId UNIQUEIDENTIFIER;
    DECLARE @existingProcessId UNIQUEIDENTIFIER;
    DECLARE @StackOrder BIGINT = 0;
    DECLARE @rootFormIndex INT;
    DECLARE @rootFormJson NVARCHAR(MAX);
    DECLARE @taskOrder BIGINT;
    DECLARE @taskType TINYINT;
    DECLARE @taskProcessId UNIQUEIDENTIFIER;
    DECLARE @taskFormJson NVARCHAR(MAX);
    DECLARE @taskFieldJson NVARCHAR(MAX);
    DECLARE @taskFormId UNIQUEIDENTIFIER;
    DECLARE @taskFieldId UNIQUEIDENTIFIER;
    DECLARE @taskFieldPosition INT;
    DECLARE @taskParentFieldId UNIQUEIDENTIFIER;
    DECLARE @taskParentFormId UNIQUEIDENTIFIER;
    DECLARE @taskFormIndex INT;
    DECLARE @formName NVARCHAR(255);
    DECLARE @formLabel NVARCHAR(255);
    DECLARE @formPosition INT;
    DECLARE @formActive BIT;
    DECLARE @formIdRaw NVARCHAR(128);
    DECLARE @inputFormId UNIQUEIDENTIFIER;
    DECLARE @effectiveFormId UNIQUEIDENTIFIER;
    DECLARE @existingFormId UNIQUEIDENTIFIER;
    DECLARE @fieldName NVARCHAR(255);
    DECLARE @fieldLabel NVARCHAR(255);
    DECLARE @fieldType NVARCHAR(64);
    DECLARE @fieldAbbreviation NVARCHAR(255);
    DECLARE @fieldActive BIT;
    DECLARE @fieldIdRaw NVARCHAR(128);
    DECLARE @inputFieldId UNIQUEIDENTIFIER;
    DECLARE @effectiveFieldId UNIQUEIDENTIFIER;
    DECLARE @existingFieldId UNIQUEIDENTIFIER;
    DECLARE @fieldIndex INT;
    DECLARE @formFieldJson NVARCHAR(MAX);
    DECLARE @optionIndex INT;
    DECLARE @optionJson NVARCHAR(MAX);
    DECLARE @fieldOptionIdRaw NVARCHAR(128);
    DECLARE @fieldOptionId UNIQUEIDENTIFIER;
    DECLARE @optionName NVARCHAR(256);
    DECLARE @optionValue NVARCHAR(256);
    DECLARE @optionValueJson NVARCHAR(MAX);
    DECLARE @optionType NVARCHAR(256);
    DECLARE @optionAttributesJson NVARCHAR(MAX);
    DECLARE @existingOptionId UNIQUEIDENTIFIER;
    DECLARE @enumOptionIndex INT;
    DECLARE @enumOptionJson NVARCHAR(MAX);
    DECLARE @inputEnumOptionIdRaw NVARCHAR(128);
    DECLARE @inputEnumOptionId UNIQUEIDENTIFIER;
    DECLARE @effectiveEnumOptionId UNIQUEIDENTIFIER;
    DECLARE @enumOptionText NVARCHAR(256);
    DECLARE @enumPosition INT;
    DECLARE @enumActive BIT;
    DECLARE @childFormIndex INT;
    DECLARE @childFormJson NVARCHAR(MAX);
    DECLARE @finalOptionIndex INT;
    DECLARE @finalOptionJson NVARCHAR(MAX);
    DECLARE @finalOptionName NVARCHAR(256);
    DECLARE @finalOptionType NVARCHAR(256);
    DECLARE @finalOptionValueJson NVARCHAR(MAX);
    DECLARE @finalOptionValue NVARCHAR(16);
    DECLARE @childFieldIdRaw NVARCHAR(128);
    DECLARE @childFieldId UNIQUEIDENTIFIER;
    DECLARE @childTargetFormId UNIQUEIDENTIFIER;
    DECLARE @childTargetFieldId UNIQUEIDENTIFIER;
    DECLARE @activeChildIndex INT;
    DECLARE @finalFormFieldId UNIQUEIDENTIFIER;
    DECLARE @finalOptionId UNIQUEIDENTIFIER;
    DECLARE @inactiveChildIndex INT;
    DECLARE @finalFormFieldIdInactive UNIQUEIDENTIFIER;
    DECLARE @finalOptionIdInactive UNIQUEIDENTIFIER;
    DECLARE @regularFormFieldId UNIQUEIDENTIFIER;
    DECLARE @regularOptionId UNIQUEIDENTIFIER;


    /* Legacy QueryUserByName + first returned user. */
    SELECT TOP (1)
        @userId = u.id
    FROM users AS u
    WHERE u.username LIKE (@username + '%');

    IF @userId IS NULL
    BEGIN
        THROW 51060, 'Authenticated user was not found.', 1;
    END;

    IF ISJSON(@templatesJson) <> 1
    BEGIN
        THROW 51061, 'Process template payload is not valid JSON.', 1;
    END;

    IF LEFT(LTRIM(@templatesJson), 1) <> '['
    BEGIN
        THROW 51062, 'Process template payload must be a JSON array.', 1;
    END;

    /* Reusable JSON work queues. Table variables are declared once because
        T-SQL variable scope is the complete batch, even when a declaration
        appears inside a loop. Each queue is cleared before reuse. */
    DECLARE @RootForms TABLE (
        form_index INT NOT NULL PRIMARY KEY,
        form_json NVARCHAR(MAX) NOT NULL
    );

    DECLARE @FormFields TABLE (
        field_index INT NOT NULL PRIMARY KEY,
        field_json NVARCHAR(MAX) NOT NULL
    );

    DECLARE @FieldOptions TABLE (
        option_index INT NOT NULL PRIMARY KEY,
        option_json NVARCHAR(MAX) NOT NULL
    );

    DECLARE @EnumOptions TABLE (
        option_index INT NOT NULL PRIMARY KEY,
        option_json NVARCHAR(MAX) NOT NULL
    );

    DECLARE @ChildForms TABLE (
        form_index INT NOT NULL PRIMARY KEY,
        form_json NVARCHAR(MAX) NOT NULL
    );

    DECLARE @FinalizeFieldOptions TABLE (
        option_index INT NOT NULL PRIMARY KEY,
        option_json NVARCHAR(MAX) NOT NULL
    );

    DECLARE @ActiveChildFields TABLE (
        value_index INT NOT NULL PRIMARY KEY,
        child_field_id_raw NVARCHAR(128) NOT NULL
    );

    DECLARE @InactiveChildFields TABLE (
        value_index INT NOT NULL PRIMARY KEY,
        child_field_id_raw NVARCHAR(128) NOT NULL
    );

    /* Resolved IDs mirror the fact that legacy mutates Form/Field IDs in
        memory after name-based lookup. CHILD_FORMVALUE_LABEL processing later
        consumes those resolved IDs, not the original JSON IDs. */
    DECLARE @ResolvedFields TABLE (
        form_id UNIQUEIDENTIFIER NOT NULL,
        field_index INT NOT NULL,
        field_id UNIQUEIDENTIFIER NOT NULL,
        PRIMARY KEY (form_id, field_index)
    );

    DECLARE @ResolvedChildForms TABLE (
        parent_form_id UNIQUEIDENTIFIER NOT NULL,
        parent_field_id UNIQUEIDENTIFIER NOT NULL,
        child_index INT NOT NULL,
        child_form_id UNIQUEIDENTIFIER NOT NULL,
        PRIMARY KEY (parent_form_id, parent_field_id, child_index)
    );

    /* -------------------------------------------------------------
        Process queue: preserve Vec<Process> order from the JSON array.
        ------------------------------------------------------------- */
    DECLARE @ProcessQueue TABLE (
        process_index INT NOT NULL PRIMARY KEY,
        process_json NVARCHAR(MAX) NOT NULL
    );

    DECLARE @Tasks TABLE (
        stack_order BIGINT NOT NULL PRIMARY KEY,
        task_type TINYINT NOT NULL,
        process_id UNIQUEIDENTIFIER NULL,
        form_json NVARCHAR(MAX) NULL,
        field_json NVARCHAR(MAX) NULL,
        form_id UNIQUEIDENTIFIER NULL,
        field_id UNIQUEIDENTIFIER NULL,
        field_position INT NULL,
        parent_field_id UNIQUEIDENTIFIER NULL,
        parent_form_id UNIQUEIDENTIFIER NULL,
        form_index INT NULL
    );

    INSERT INTO @ProcessQueue (process_index, process_json)
    SELECT
        TRY_CONVERT(INT, j.[key]),
        j.[value]
    FROM OPENJSON(@templatesJson) AS j;

    WHILE EXISTS (SELECT 1 FROM @ProcessQueue)
    BEGIN
        SELECT TOP (1)
            @processIndex = process_index,
            @processJson = process_json
        FROM @ProcessQueue
        ORDER BY process_index;

        DELETE FROM @ProcessQueue
        WHERE process_index = @processIndex;

        SET @processName = JSON_VALUE(@processJson, '$.process_name');
        IF @processName IS NULL OR LTRIM(RTRIM(@processName)) = ''
        BEGIN
            THROW 51063, 'Process name is missing.', 1;
        END;

        SET @processIdRaw = JSON_VALUE(@processJson, '$.process_id');
        SET @inputProcessId = NULL;
        SET @effectiveProcessId = NULL;
        SET @existingProcessId = NULL;

        IF @processIdRaw IS NOT NULL
        BEGIN
            SET @inputProcessId = TRY_CONVERT(UNIQUEIDENTIFIER, @processIdRaw);
            IF @inputProcessId IS NULL
            BEGIN
                THROW 51064, 'Process ID is not a valid UUID.', 1;
            END;
        END;

        /* Exact legacy insert_or_update_process name lookup. */
        SELECT TOP (1)
            @existingProcessId = p.id
        FROM processes AS p
        WHERE p.process_name = @processName
            AND p.active = 1;

        IF @existingProcessId IS NOT NULL
            AND @inputProcessId IS NOT NULL
            AND @existingProcessId <> @inputProcessId
        BEGIN
            THROW 51065, 'Process name already exists with a different ID.', 1;
        END;

        IF @existingProcessId IS NULL
        BEGIN
            SET @effectiveProcessId = COALESCE(@inputProcessId, NEWID());

            /* Exact insertprocess.sql semantics. */
            IF NOT EXISTS (
                SELECT 1
                FROM processes AS p
                WHERE p.id = @effectiveProcessId
                    AND p.process_name = @processName
                    AND p.active = 1
            )
            BEGIN
                INSERT INTO processes (
                    id,
                    process_name,
                    created_by,
                    active
                )
                VALUES (
                    @effectiveProcessId,
                    @processName,
                    @userId,
                    1
                );
            END;

            /* Exact post-insert QueryProcessIdByProcessNameResultData lookup. */
            SELECT TOP (1)
                @effectiveProcessId = p.id
            FROM processes AS p
            WHERE p.process_name = @processName
                AND p.active = 1;
        END
        ELSE
        BEGIN
            SET @effectiveProcessId = @existingProcessId;
        END;

        IF @effectiveProcessId IS NULL
        BEGIN
            THROW 51066, 'Process was not found after persistence.', 1;
        END;

        /* Legacy insert_forms_for_process(): Option<Vec<Form>> must exist. */
        IF JSON_QUERY(@processJson, '$.forms') IS NULL
        BEGIN
            THROW 51067, 'Process has no forms.', 1;
        END;

        /* -------------------------------------------------------------
            Stack for forms/fields. Task type:
                1 = FORM_BEGIN
                2 = FIELD_BEGIN
                3 = FIELD_FINALIZE
            A monotonically increasing stack_order gives deterministic LIFO
            semantics without any procedure or dynamic SQL.
            ------------------------------------------------------------- */

        DELETE FROM @Tasks;
        DELETE FROM @ResolvedFields;
        DELETE FROM @ResolvedChildForms;
        SET @StackOrder = 0;

        /* Push root forms in reverse array order so the first JSON form is
            processed first by the LIFO stack. */
        DELETE FROM @RootForms;
        INSERT INTO @RootForms (form_index, form_json)
        SELECT
            TRY_CONVERT(INT, j.[key]),
            j.[value]
        FROM OPENJSON(@processJson, '$.forms') AS j;


        WHILE EXISTS (SELECT 1 FROM @RootForms)
        BEGIN
            SELECT TOP (1)
                @rootFormIndex = form_index,
                @rootFormJson = form_json
            FROM @RootForms
            ORDER BY form_index DESC;

            DELETE FROM @RootForms
            WHERE form_index = @rootFormIndex;

            SET @StackOrder += 1;
            INSERT INTO @Tasks (
                stack_order,
                task_type,
                process_id,
                form_json,
                parent_field_id,
                parent_form_id,
                form_index
            )
            VALUES (
                @StackOrder,
                1,
                @effectiveProcessId,
                @rootFormJson,
                NULL,
                NULL,
                @rootFormIndex
            );
        END;

        WHILE EXISTS (SELECT 1 FROM @Tasks)
        BEGIN
            SELECT TOP (1)
                @taskOrder = stack_order,
                @taskType = task_type,
                @taskProcessId = process_id,
                @taskFormJson = form_json,
                @taskFieldJson = field_json,
                @taskFormId = form_id,
                @taskFieldId = field_id,
                @taskFieldPosition = field_position,
                @taskParentFieldId = parent_field_id,
                @taskParentFormId = parent_form_id,
                @taskFormIndex = form_index
            FROM @Tasks
            ORDER BY stack_order DESC;

            DELETE FROM @Tasks
            WHERE stack_order = @taskOrder;

            /* =========================================================
                FORM_BEGIN
                Mirrors upsert_form() and, for root forms,
                insert_forms_for_process().
                ========================================================= */
            IF @taskType = 1
            BEGIN
                SET @formName = JSON_VALUE(@taskFormJson, '$.form_name');
                IF @formName IS NULL OR LTRIM(RTRIM(@formName)) = ''
                BEGIN
                    THROW 51068, 'Form name is missing.', 1;
                END;

                SET @formLabel = COALESCE(JSON_VALUE(@taskFormJson, '$.form_label'), @formName);
                SET @formPosition = TRY_CONVERT(INT, JSON_VALUE(@taskFormJson, '$.form_position'));

                IF @formPosition IS NULL
                BEGIN
                    THROW 51069, 'Form position is missing or invalid.', 1;
                END;

                SET @formActive = CASE
                    WHEN JSON_VALUE(@taskFormJson, '$.active') IS NULL THEN 1
                    WHEN LOWER(JSON_VALUE(@taskFormJson, '$.active')) = 'true' THEN 1
                    ELSE 0
                END;

                SET @formIdRaw = JSON_VALUE(@taskFormJson, '$.form_id');
                SET @inputFormId = NULL;
                SET @effectiveFormId = NULL;
                SET @existingFormId = NULL;

                IF @formIdRaw IS NOT NULL
                BEGIN
                    SET @inputFormId = TRY_CONVERT(UNIQUEIDENTIFIER, @formIdRaw);
                    IF @inputFormId IS NULL
                    BEGIN
                        THROW 51070, 'Form ID is not a valid UUID.', 1;
                    END;
                END;

                /* Exact legacy QueryFormIdByFormNameResultData lookup. */
                SELECT TOP (1)
                    @existingFormId = f.id
                FROM forms AS f
                WHERE f.form_name = @formName
                    AND f.active = 1;

                SET @effectiveFormId = COALESCE(@existingFormId, @inputFormId, NEWID());

                /* Exact insertform.sql semantics: resolve by ID, not by name. */
                IF NOT EXISTS (
                    SELECT 1
                    FROM forms AS f
                    WHERE f.id = @effectiveFormId
                )
                BEGIN
                    INSERT INTO forms (
                        id,
                        form_name,
                        form_label,
                        active,
                        created_by
                    )
                    VALUES (
                        @effectiveFormId,
                        @formName,
                        @formLabel,
                        @formActive,
                        @userId
                    );
                END
                ELSE
                BEGIN
                    UPDATE forms
                    SET
                        form_name = @formName,
                        form_label = @formLabel,
                        active = @formActive,
                        created_by = @userId,
                        changed_at = SYSDATETIME()
                    WHERE
                        id = @effectiveFormId
                        AND ((form_name <> @formName) OR (form_label <> @formLabel) OR (active <> @formActive));
                END;

                /* Child form: exact insert_form_form_fields() relation.
                    Direction is CHILD FORM -> PARENT FORM field. */
                IF @taskParentFieldId IS NOT NULL
                BEGIN
                    IF NOT EXISTS (
                        SELECT 1
                        FROM form_form_fields AS fff
                        WHERE
                            fff.form_id = @effectiveFormId
                            AND fff.field_id = @taskParentFieldId
                            AND fff.active = 1
                    )
                    BEGIN
                        INSERT INTO form_form_fields (
                            form_id,
                            field_id,
                            created_by,
                            active
                        )
                        VALUES (
                            @effectiveFormId,
                            @taskParentFieldId,
                            @userId,
                            1
                        );
                    END
                    ELSE
                    BEGIN
                        UPDATE form_form_fields
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_id = @effectiveFormId
                            AND field_id = @taskParentFieldId
                            AND active = 1;

                        INSERT INTO form_form_fields (
                            id,
                            form_id,
                            field_id,
                            created_by,
                            active,
                            created_at,
                            changed_at
                        )
                        VALUES (
                            NEWID(),
                            @effectiveFormId,
                            @taskParentFieldId,
                            @userId,
                            1,
                            SYSDATETIME(),
                            SYSDATETIME()
                        );
                    END;
                END
                ELSE
                BEGIN
                    /* Root form: exact QueryProcessFormByIdResultData + insertprocessforms.sql semantics. */
                    IF NOT EXISTS (
                        SELECT 1
                        FROM process_forms AS pf
                        WHERE
                            pf.process_id = @taskProcessId
                            AND pf.form_id = @effectiveFormId
                            AND pf.form_position = @formPosition
                            AND pf.active = 1
                    )
                    BEGIN
                        IF NOT EXISTS (
                            SELECT 1
                            FROM process_forms AS pf
                            WHERE
                                pf.process_id = @taskProcessId
                                AND pf.form_id = @effectiveFormId
                        )
                        BEGIN
                            INSERT INTO process_forms (
                                process_id,
                                form_id,
                                form_position,
                                active,
                                created_by
                            )
                            VALUES (
                                @taskProcessId,
                                @effectiveFormId,
                                @formPosition,
                                @formActive,
                                @userId
                            );
                        END
                        ELSE
                        BEGIN
                            UPDATE process_forms
                            SET
                                form_position = @formPosition,
                                active = @formActive,
                                created_by = @userId,
                                changed_at = SYSDATETIME()
                            WHERE
                                process_id = @taskProcessId
                                AND form_id = @effectiveFormId
                                AND (form_position <> @formPosition OR active <> @formActive);
                        END;
                    END;
                END;

                IF @taskParentFieldId IS NOT NULL
                BEGIN
                    DELETE FROM @ResolvedChildForms
                    WHERE parent_form_id = @taskParentFormId
                        AND parent_field_id = @taskParentFieldId
                        AND child_index = @taskFormIndex;

                    INSERT INTO @ResolvedChildForms (
                        parent_form_id,
                        parent_field_id,
                        child_index,
                        child_form_id
                    )
                    VALUES (
                        @taskParentFormId,
                        @taskParentFieldId,
                        @taskFormIndex,
                        @effectiveFormId
                    );
                END;

                /* Push FIELD_BEGIN tasks in reverse JSON order. */
                INSERT INTO @FormFields (field_index, field_json)
                SELECT
                    TRY_CONVERT(INT, j.[key]),
                    j.[value]
                FROM OPENJSON(@taskFormJson, '$.form_fields') AS j;


                WHILE EXISTS (SELECT 1 FROM @FormFields)
                BEGIN
                    SELECT TOP (1)
                        @fieldIndex = field_index,
                        @formFieldJson = field_json
                    FROM @FormFields
                    ORDER BY field_index DESC;

                    DELETE FROM @FormFields
                    WHERE field_index = @fieldIndex;

                    SET @StackOrder += 1;
                    INSERT INTO @Tasks (
                        stack_order,
                        task_type,
                        process_id,
                        field_json,
                        form_id,
                        field_position,
                        parent_field_id,
                        parent_form_id,
                        form_index
                    )
                    VALUES (
                        @StackOrder,
                        2,
                        @taskProcessId,
                        @formFieldJson,
                        @effectiveFormId,
                        @fieldIndex,
                        NULL,
                        NULL,
                        @fieldIndex
                    );
                END;
            END

            /* =========================================================
                FIELD_BEGIN
                Mirrors insert_fields() up to (but not including) its
                form_fields + apply_form_field_options calls.
                ========================================================= */
            ELSE IF @taskType = 2
            BEGIN
                SET @fieldName = JSON_VALUE(@taskFieldJson, '$.field_name');
                SET @fieldType = JSON_VALUE(@taskFieldJson, '$.field_type');

                IF @fieldName IS NULL OR LTRIM(RTRIM(@fieldName)) = ''
                BEGIN
                    THROW 51071, 'Field name is missing.', 1;
                END;

                IF @fieldType IS NULL OR LTRIM(RTRIM(@fieldType)) = ''
                BEGIN
                    THROW 51072, 'Field type is missing.', 1;
                END;

                SET @fieldLabel = COALESCE(JSON_VALUE(@taskFieldJson, '$.field_label'), @fieldName);
                SET @fieldAbbreviation = COALESCE(
                    JSON_VALUE(@taskFieldJson, '$.field_abbreviation'),
                    CONVERT(NVARCHAR(36), NEWID())
                );
                SET @fieldActive = CASE
                    WHEN JSON_VALUE(@taskFieldJson, '$.active') IS NULL THEN 1
                    WHEN LOWER(JSON_VALUE(@taskFieldJson, '$.active')) = 'true' THEN 1
                    ELSE 0
                END;

                SET @fieldIdRaw = JSON_VALUE(@taskFieldJson, '$.field_id');
                SET @inputFieldId = NULL;
                SET @effectiveFieldId = NULL;
                SET @existingFieldId = NULL;

                IF @fieldIdRaw IS NOT NULL
                BEGIN
                    SET @inputFieldId = TRY_CONVERT(UNIQUEIDENTIFIER, @fieldIdRaw);
                    IF @inputFieldId IS NULL
                    BEGIN
                        THROW 51073, 'Field ID is not a valid UUID.', 1;
                    END;
                END;

                /* Exact QueryFieldIdByFieldNameResultData lookup. */
                SELECT TOP (1)
                    @existingFieldId = f.id
                FROM fields AS f
                WHERE
                    f.field_name = @fieldName
                    AND f.field_type = @fieldType
                    AND f.active = 1;

                SET @effectiveFieldId = COALESCE(@existingFieldId, @inputFieldId, NEWID());

                DELETE FROM @ResolvedFields
                WHERE form_id = @taskFormId
                    AND field_index = @taskFieldPosition;

                INSERT INTO @ResolvedFields (form_id, field_index, field_id)
                VALUES (@taskFormId, @taskFieldPosition, @effectiveFieldId);

                /* Exact insertfield.sql semantics. */
                IF NOT EXISTS (
                    SELECT 1
                    FROM fields AS f
                    WHERE f.id = @effectiveFieldId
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
                        @effectiveFieldId,
                        @fieldName,
                        @fieldLabel,
                        @fieldAbbreviation,
                        @fieldType,
                        @fieldActive,
                        @userId
                    );
                END
                ELSE
                BEGIN
                    UPDATE fields
                    SET
                        field_name = @fieldName,
                        field_label = @fieldLabel,
                        active = @fieldActive,
                        created_by = @userId,
                        changed_at = SYSDATETIME()
                    WHERE
                        id = @effectiveFieldId
                        AND ((field_name <> @fieldName) OR (field_label <> @fieldLabel) OR (active <> @fieldActive));
                END;

                /* ---------------------------------------------------------
                    import_field_options_and_values()
                    --------------------------------------------------------- */
                DELETE FROM @FieldOptions;
                INSERT INTO @FieldOptions (option_index, option_json)
                SELECT
                    TRY_CONVERT(INT, j.[key]),
                    j.[value]
                FROM OPENJSON(@taskFieldJson, '$.field_options') AS j;


                WHILE EXISTS (SELECT 1 FROM @FieldOptions)
                BEGIN
                    SELECT TOP (1)
                        @optionIndex = option_index,
                        @optionJson = option_json
                    FROM @FieldOptions
                    ORDER BY option_index;

                    DELETE FROM @FieldOptions
                    WHERE option_index = @optionIndex;

                    SET @fieldOptionIdRaw = JSON_VALUE(@optionJson, '$.id');
                    IF @fieldOptionIdRaw IS NULL
                    BEGIN
                        THROW 51074, 'Field option ID is missing.', 1;
                    END;

                    SET @fieldOptionId = TRY_CONVERT(UNIQUEIDENTIFIER, @fieldOptionIdRaw);
                    IF @fieldOptionId IS NULL
                    BEGIN
                        THROW 51075, 'Field option ID is not a valid UUID.', 1;
                    END;

                    SET @optionName = JSON_VALUE(@optionJson, '$.option');
                    IF @optionName IS NULL OR LTRIM(RTRIM(@optionName)) = ''
                    BEGIN
                        THROW 51076, 'Field option name is missing.', 1;
                    END;

                    SET @optionType = UPPER(@optionName);

                    IF @optionType = 'CHILD_FORMVALUE_LABEL'
                    BEGIN
                        /* Legacy unwraps field_option.value; None is an error. */
                        SET @optionValueJson = JSON_QUERY(@optionJson, '$.value');
                        IF @optionValueJson IS NULL
                        BEGIN
                            THROW 51077, 'CHILD_FORMVALUE_LABEL option value is missing.', 1;
                        END;

                        SET @optionValue = CASE
                            WHEN EXISTS (
                                SELECT 1
                                FROM OPENJSON(@optionValueJson, '$.active')
                            ) THEN 'true'
                            ELSE 'false'
                        END;
                    END
                    ELSE
                    BEGIN
                        /* Legacy import_field_options_and_values() defaults to true. */
                        SET @optionValue = CASE
                            WHEN JSON_VALUE(@optionJson, '$.active') IS NULL THEN 'true'
                            WHEN LOWER(JSON_VALUE(@optionJson, '$.active')) = 'true' THEN 'true'
                            ELSE 'false'
                        END;
                    END;

                    SET @optionName = LOWER(@optionName);
                    SET @optionValue = LOWER(@optionValue);
                    SET @existingOptionId = NULL;

                    IF NOT EXISTS (
                        SELECT 1
                        FROM field_options AS fo
                        WHERE fo.option_name = @optionName
                    )
                    BEGIN
                        INSERT INTO field_options (
                            id,
                            option_name,
                            active,
                            created_by
                        )
                        VALUES (
                            @fieldOptionId,
                            @optionName,
                            1,
                            @userId
                        );
                    END;

                    SELECT TOP (1)
                        @existingOptionId = fo.id
                    FROM field_options AS fo
                    WHERE
                        fo.option_name = @optionName
                        AND fo.active = 1;

                    /* Attributes belong to the shared option definition. Missing
                       attributes preserve existing rows; an explicit [] clears them. */
                    SET @optionAttributesJson = JSON_QUERY(@optionJson, '$.attributes');
                    IF EXISTS (
                        SELECT 1
                        FROM OPENJSON(@optionJson)
                        WHERE [key] = 'attributes' AND [type] <> 0
                    )
                    BEGIN
                        IF NOT EXISTS (
                            SELECT 1
                            FROM OPENJSON(@optionJson)
                            WHERE [key] = 'attributes' AND [type] = 4
                        )
                        THROW 51270, 'Field option attributes must be a JSON array.', 1;

                        IF EXISTS (
                            SELECT 1
                            FROM OPENJSON(@optionAttributesJson)
                            WHERE [type] <> 5
                        )
                            THROW 51271, 'Each field option attribute must be a JSON object.', 1;

                        IF EXISTS (
                            SELECT 1
                            FROM OPENJSON(@optionAttributesJson) AS attribute_item
                            WHERE NOT EXISTS (
                                SELECT 1
                                FROM OPENJSON(attribute_item.[value]) AS attribute_property
                                WHERE attribute_property.[key] = 'attribute'
                                  AND attribute_property.[type] = 1
                            )
                        )
                        THROW 51272, 'Field option attribute object requires a string attribute property.', 1;

                        IF EXISTS (
                            SELECT 1
                            FROM OPENJSON(@optionAttributesJson) AS attribute_item
                            CROSS APPLY OPENJSON(attribute_item.[value]) AS attribute_property
                            WHERE attribute_property.[key] = 'id'
                              AND attribute_property.[type] <> 0
                              AND (attribute_property.[type] <> 1 OR TRY_CONVERT(UNIQUEIDENTIFIER, attribute_property.[value]) IS NULL)
                        )
                            THROW 51273, 'Field option attribute id must be a valid UUID when provided.', 1;

                        IF EXISTS (
                            SELECT 1
                            FROM OPENJSON(@optionAttributesJson) AS attribute_item
                            CROSS APPLY OPENJSON(attribute_item.[value]) AS attribute_property
                            WHERE attribute_property.[key] = 'active'
                              AND attribute_property.[type] <> 0
                              AND attribute_property.[type] <> 3
                        )
                            THROW 51274, 'Field option attribute active must be a JSON boolean when provided.', 1;

                        IF EXISTS (
                            SELECT 1
                            FROM OPENJSON(@optionAttributesJson) AS attribute_item
                            CROSS APPLY (VALUES (JSON_VALUE(attribute_item.[value], '$.attribute'))) AS attribute_value(option_attribute)
                            WHERE
                                DATALENGTH(CONVERT(VARCHAR(MAX), attribute_value.option_attribute)) > 256
                                OR DATALENGTH(CONVERT(NVARCHAR(MAX), CONVERT(VARCHAR(MAX), attribute_value.option_attribute))) <> DATALENGTH(attribute_value.option_attribute)
                                OR CONVERT(NVARCHAR(MAX), CONVERT(VARCHAR(MAX), attribute_value.option_attribute)) COLLATE Latin1_General_100_BIN2
                                    <> attribute_value.option_attribute COLLATE Latin1_General_100_BIN2
                        )
                            THROW 51275, 'Field option attributes must be losslessly representable in VARCHAR(256).', 1;

                        DELETE FROM field_option_attributes
                        WHERE field_option_id = @existingOptionId;

                        INSERT INTO field_option_attributes (
                            id,
                            field_option_id,
                            option_attribute,
                            active,
                            created_by
                        )
                        SELECT
                            COALESCE(TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(attribute_item.[value], '$.id')), NEWID()),
                            @existingOptionId,
                            JSON_VALUE(attribute_item.[value], '$.attribute'),
                            CASE WHEN LOWER(JSON_VALUE(attribute_item.[value], '$.active')) = 'false' THEN CONVERT(BIT, 0)
                                 ELSE CONVERT(BIT, 1) END,
                            @userId
                        FROM OPENJSON(@optionAttributesJson) AS attribute_item;
                    END;

                    IF NOT EXISTS (
                        SELECT 1
                        FROM field_field_options AS ffo
                        WHERE
                            ffo.field_option_id = @existingOptionId
                            AND ffo.field_id = @effectiveFieldId
                    )
                    BEGIN
                        INSERT INTO field_field_options (
                            field_option_id,
                            field_id,
                            active,
                            created_by
                        )
                        VALUES (
                            @existingOptionId,
                            @effectiveFieldId,
                            1,
                            @userId
                        );
                    END;

                    IF @optionValue = 'false'
                    BEGIN
                        UPDATE ffo
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        FROM field_field_options AS ffo
                        WHERE
                            ffo.field_option_id = @existingOptionId
                            AND ffo.field_id = @effectiveFieldId;
                    END
                    ELSE IF @optionValue = 'true'
                    BEGIN
                        UPDATE ffo
                        SET
                            active = 1,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        FROM field_field_options AS ffo
                        WHERE
                            ffo.field_option_id = @existingOptionId
                            AND ffo.field_id = @effectiveFieldId;
                    END;
                END;

                /* ---------------------------------------------------------
                    ENUM -> import_enum_options()
                    --------------------------------------------------------- */
                IF UPPER(@fieldType) = 'ENUM'
                BEGIN
                    DELETE FROM @EnumOptions;
                    INSERT INTO @EnumOptions (option_index, option_json)
                    SELECT
                        TRY_CONVERT(INT, j.[key]),
                        j.[value]
                    FROM OPENJSON(@taskFieldJson, '$.enum_options') AS j;

                    WHILE EXISTS (SELECT 1 FROM @EnumOptions)
                    BEGIN
                        SELECT TOP (1)
                            @enumOptionIndex = option_index,
                            @enumOptionJson = option_json
                        FROM @EnumOptions
                        ORDER BY option_index;

                        DELETE FROM @EnumOptions
                        WHERE option_index = @enumOptionIndex;

                        SET @inputEnumOptionIdRaw = JSON_VALUE(@enumOptionJson, '$.id');
                        SET @inputEnumOptionId = NULL;

                        IF @inputEnumOptionIdRaw IS NOT NULL
                        BEGIN
                            SET @inputEnumOptionId = TRY_CONVERT(UNIQUEIDENTIFIER, @inputEnumOptionIdRaw);
                            IF @inputEnumOptionId IS NULL
                            BEGIN
                                THROW 51078, 'Enum option ID is not a valid UUID.', 1;
                            END;
                        END;

                        SET @enumOptionText = JSON_VALUE(@enumOptionJson, '$.option');
                        IF @enumOptionText IS NULL
                        BEGIN
                            THROW 51079, 'Enum option text is missing.', 1;
                        END;

                        SET @enumPosition = TRY_CONVERT(INT, JSON_VALUE(@enumOptionJson, '$.position'));
                        IF @enumPosition IS NULL
                        BEGIN
                            THROW 51080, 'Enum option position is missing.', 1;
                        END;

                        SET @enumActive = CASE
                            WHEN JSON_VALUE(@enumOptionJson, '$.active') IS NULL THEN 1
                            WHEN LOWER(JSON_VALUE(@enumOptionJson, '$.active')) = 'true' THEN 1
                            ELSE 0
                        END;

                        SET @effectiveEnumOptionId = NULL;

                        /* Exact QueryEnumOptionsResultData matching semantics:
                            active enum option with matching id for the current
                            field/form relation. */
                        IF @inputEnumOptionId IS NOT NULL
                        BEGIN
                            SELECT TOP (1)
                                @effectiveEnumOptionId = eo.id
                            FROM enum_options AS eo
                            INNER JOIN form_fields AS ff
                                ON ff.field_id = eo.field_id
                                AND ff.form_id = @taskFormId
                                AND ff.active = 1
                            WHERE
                                eo.field_id = @effectiveFieldId
                                AND eo.id = @inputEnumOptionId
                                AND eo.active = 1;
                        END;

                        IF @effectiveEnumOptionId IS NULL
                        BEGIN
                            SET @effectiveEnumOptionId = COALESCE(
                                @inputEnumOptionId,
                                NEWID()
                            );
                        END;

                        /* Exact insertenumoption.sql semantics:
                            active is forced to 1 on INSERT. */
                        IF NOT EXISTS (
                            SELECT 1
                            FROM enum_options AS eo
                            WHERE
                                eo.id = @effectiveEnumOptionId
                                AND eo.field_id = @effectiveFieldId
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
                                @effectiveEnumOptionId,
                                @effectiveFieldId,
                                @enumOptionText,
                                @enumPosition,
                                1,
                                @userId
                            );
                        END
                        ELSE
                        BEGIN
                            UPDATE enum_options
                            SET
                                enum_option = @enumOptionText,
                                enum_position = @enumPosition,
                                active = @enumActive,
                                created_by = @userId,
                                changed_at = SYSDATETIME()
                            WHERE
                                id = @effectiveEnumOptionId
                                AND field_id = @effectiveFieldId
                                AND (
                                    enum_option <> @enumOptionText
                                    OR enum_position <> @enumPosition
                                    OR active <> @enumActive
                                );
                        END;
                    END;
                END;

                /* ---------------------------------------------------------
                    FORM -> insert_child_forms() recursively. FIELD_FINALIZE
                    must remain below all child-form tasks so that the legacy
                    parent-field option application runs after children and
                    their fields have been persisted.
                    --------------------------------------------------------- */
                SET @StackOrder += 1;
                INSERT INTO @Tasks (
                    stack_order,
                    task_type,
                    process_id,
                    field_json,
                    form_id,
                    field_id,
                    field_position,
                    parent_field_id,
                    parent_form_id,
                    form_index
                )
                VALUES (
                    @StackOrder,
                    3,
                    @taskProcessId,
                    @taskFieldJson,
                    @taskFormId,
                    @effectiveFieldId,
                    @taskFieldPosition,
                    NULL,
                    NULL,
                    @taskFieldPosition
                );

                IF UPPER(@fieldType) = 'FORM'
                    AND JSON_QUERY(@taskFieldJson, '$.child_forms') IS NOT NULL
                BEGIN
                    DELETE FROM @ChildForms;
                    INSERT INTO @ChildForms (form_index, form_json)
                    SELECT
                        TRY_CONVERT(INT, j.[key]),
                        j.[value]
                    FROM OPENJSON(@taskFieldJson, '$.child_forms') AS j;


                    WHILE EXISTS (SELECT 1 FROM @ChildForms)
                    BEGIN
                        SELECT TOP (1)
                            @childFormIndex = form_index,
                            @childFormJson = form_json
                        FROM @ChildForms
                        ORDER BY form_index DESC;

                        DELETE FROM @ChildForms
                        WHERE form_index = @childFormIndex;

                        SET @StackOrder += 1;
                        INSERT INTO @Tasks (
                            stack_order,
                            task_type,
                            process_id,
                            form_json,
                            parent_field_id,
                            parent_form_id,
                            form_index
                        )
                        VALUES (
                            @StackOrder,
                            1,
                            @taskProcessId,
                            @childFormJson,
                            @effectiveFieldId,
                            @taskFormId,
                            @childFormIndex
                        );
                    END;
                END;
            END

            /* =========================================================
                FIELD_FINALIZE
                Mirrors insert_form_field() and apply_form_field_options()
                after all recursive child forms have been imported.
                ========================================================= */
            ELSE IF @taskType = 3
            BEGIN
                SET @fieldActive = CASE
                    WHEN JSON_VALUE(@taskFieldJson, '$.active') IS NULL THEN 1
                    WHEN LOWER(JSON_VALUE(@taskFieldJson, '$.active')) = 'true' THEN 1
                    ELSE 0
                END;

                /* Exact insertformfield.sql semantics. */
                IF NOT EXISTS (
                    SELECT 1
                    FROM form_fields AS ff
                    WHERE
                        ff.form_id = @taskFormId
                        AND ff.field_id = @taskFieldId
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
                        @taskFormId,
                        @taskFieldId,
                        @taskFieldPosition,
                        @fieldActive,
                        @userId
                    );
                END
                ELSE
                BEGIN
                    UPDATE form_fields
                    SET
                        field_position = @taskFieldPosition,
                        active = @fieldActive,
                        created_by = @userId,
                        changed_at = SYSDATETIME()
                    WHERE
                        form_id = @taskFormId
                        AND field_id = @taskFieldId
                        AND ((field_position <> @taskFieldPosition) OR (active <> @fieldActive));
                END;

                /* Exact apply_form_field_options() semantics with loading=false:
                    SetFormFieldOptions is always chosen. */
                DELETE FROM @FinalizeFieldOptions;
                INSERT INTO @FinalizeFieldOptions (option_index, option_json)
                SELECT
                    TRY_CONVERT(INT, j.[key]),
                    j.[value]
                FROM OPENJSON(@taskFieldJson, '$.field_options') AS j;


                WHILE EXISTS (SELECT 1 FROM @FinalizeFieldOptions)
                BEGIN
                    SELECT TOP (1)
                        @finalOptionIndex = option_index,
                        @finalOptionJson = option_json
                    FROM @FinalizeFieldOptions
                    ORDER BY option_index;

                    DELETE FROM @FinalizeFieldOptions
                    WHERE option_index = @finalOptionIndex;

                    SET @finalOptionName = JSON_VALUE(@finalOptionJson, '$.option');
                    IF @finalOptionName IS NULL OR LTRIM(RTRIM(@finalOptionName)) = ''
                    BEGIN
                        THROW 51081, 'Field option name is missing.', 1;
                    END;

                    SET @finalOptionType = UPPER(@finalOptionName);

                    IF @finalOptionType = 'CHILD_FORMVALUE_LABEL'
                    BEGIN
                        SET @finalOptionValueJson = JSON_QUERY(@finalOptionJson, '$.value');

                        /* Legacy SetFormFieldOptions silently skips None here. */
                        IF @finalOptionValueJson IS NOT NULL
                        BEGIN
                            /* active[] -> value=true */
                            DELETE FROM @ActiveChildFields;
                            INSERT INTO @ActiveChildFields (value_index, child_field_id_raw)
                            SELECT
                                TRY_CONVERT(INT, j.[key]),
                                j.[value]
                            FROM OPENJSON(@finalOptionValueJson, '$.active') AS j
                            WHERE j.[type] = 1;


                            WHILE EXISTS (SELECT 1 FROM @ActiveChildFields)
                            BEGIN
                                SELECT TOP (1)
                                    @activeChildIndex = value_index,
                                    @childFieldIdRaw = child_field_id_raw
                                FROM @ActiveChildFields
                                ORDER BY value_index;

                                DELETE FROM @ActiveChildFields
                                WHERE value_index = @activeChildIndex;

                                SET @childFieldId = TRY_CONVERT(UNIQUEIDENTIFIER, @childFieldIdRaw);
                                SET @childTargetFormId = NULL;
                                SET @childTargetFieldId = NULL;

                                SELECT TOP (1)
                                    @childTargetFormId = rcf.child_form_id,
                                    @childTargetFieldId = rf.field_id
                                FROM @ResolvedChildForms AS rcf
                                INNER JOIN @ResolvedFields AS rf
                                    ON rf.form_id = rcf.child_form_id
                                WHERE
                                    rcf.parent_form_id = @taskFormId
                                    AND rcf.parent_field_id = @taskFieldId
                                    AND LOWER(CONVERT(NVARCHAR(36), rf.field_id)) = LOWER(@childFieldIdRaw)
                                ORDER BY rcf.child_index, rf.field_index;

                                IF @childTargetFormId IS NOT NULL
                                BEGIN
                                    /* Exact formfieldoptions.sql semantics. */

                                    SELECT TOP (1)
                                        @finalFormFieldId = ff.id
                                    FROM form_fields AS ff
                                    WHERE
                                        ff.form_id = @childTargetFormId
                                        AND ff.field_id = @childTargetFieldId
                                        AND ff.active = 1;

                                    SELECT TOP (1)
                                        @finalOptionId = fo.id
                                    FROM field_options AS fo
                                    WHERE
                                        fo.option_name = LOWER(@finalOptionName)
                                        AND fo.active = 1;

                                    IF @finalFormFieldId IS NOT NULL
                                    BEGIN
                                        IF NOT EXISTS (
                                            SELECT 1
                                            FROM form_field_options AS ffo
                                            WHERE
                                                ffo.field_option_id = @finalOptionId
                                                AND ffo.form_field_id = @finalFormFieldId
                                        )
                                        BEGIN
                                            INSERT INTO form_field_options (
                                                form_field_id,
                                                field_option_id,
                                                active,
                                                created_by
                                            )
                                            VALUES (
                                                @finalFormFieldId,
                                                @finalOptionId,
                                                1,
                                                @userId
                                            );
                                        END;

                                        UPDATE ffo
                                        SET
                                            active = 1,
                                            created_by = @userId,
                                            changed_at = SYSDATETIME()
                                        FROM form_field_options AS ffo
                                        INNER JOIN form_fields AS ff
                                            ON ff.id = ffo.form_field_id
                                        WHERE
                                            ffo.field_option_id = @finalOptionId
                                            AND ffo.form_field_id = @finalFormFieldId
                                            AND ff.id = @finalFormFieldId;
                                    END;
                                END;
                            END;

                            /* inactive[] -> value=false */
                            DELETE FROM @InactiveChildFields;
                            INSERT INTO @InactiveChildFields (value_index, child_field_id_raw)
                            SELECT
                                TRY_CONVERT(INT, j.[key]),
                                j.[value]
                            FROM OPENJSON(@finalOptionValueJson, '$.inactive') AS j
                            WHERE j.[type] = 1;


                            WHILE EXISTS (SELECT 1 FROM @InactiveChildFields)
                            BEGIN
                                SELECT TOP (1)
                                    @inactiveChildIndex = value_index,
                                    @childFieldIdRaw = child_field_id_raw
                                FROM @InactiveChildFields
                                ORDER BY value_index;

                                DELETE FROM @InactiveChildFields
                                WHERE value_index = @inactiveChildIndex;

                                SET @childFieldId = TRY_CONVERT(UNIQUEIDENTIFIER, @childFieldIdRaw);
                                SET @childTargetFormId = NULL;
                                SET @childTargetFieldId = NULL;

                                SELECT TOP (1)
                                    @childTargetFormId = rcf.child_form_id,
                                    @childTargetFieldId = rf.field_id
                                FROM @ResolvedChildForms AS rcf
                                INNER JOIN @ResolvedFields AS rf
                                    ON rf.form_id = rcf.child_form_id
                                WHERE
                                    rcf.parent_form_id = @taskFormId
                                    AND rcf.parent_field_id = @taskFieldId
                                    AND LOWER(CONVERT(NVARCHAR(36), rf.field_id)) = LOWER(@childFieldIdRaw)
                                ORDER BY rcf.child_index, rf.field_index;

                                IF @childTargetFormId IS NOT NULL
                                BEGIN

                                    SELECT TOP (1)
                                        @finalFormFieldIdInactive = ff.id
                                    FROM form_fields AS ff
                                    WHERE
                                        ff.form_id = @childTargetFormId
                                        AND ff.field_id = @childTargetFieldId
                                        AND ff.active = 1;

                                    SELECT TOP (1)
                                        @finalOptionIdInactive = fo.id
                                    FROM field_options AS fo
                                    WHERE
                                        fo.option_name = LOWER(@finalOptionName)
                                        AND fo.active = 1;

                                    IF @finalFormFieldIdInactive IS NOT NULL
                                    BEGIN
                                        IF NOT EXISTS (
                                            SELECT 1
                                            FROM form_field_options AS ffo
                                            WHERE
                                                ffo.field_option_id = @finalOptionIdInactive
                                                AND ffo.form_field_id = @finalFormFieldIdInactive
                                        )
                                        BEGIN
                                            INSERT INTO form_field_options (
                                                form_field_id,
                                                field_option_id,
                                                active,
                                                created_by
                                            )
                                            VALUES (
                                                @finalFormFieldIdInactive,
                                                @finalOptionIdInactive,
                                                1,
                                                @userId
                                            );
                                        END;

                                        UPDATE ffo
                                        SET
                                            active = 0,
                                            created_by = @userId,
                                            changed_at = SYSDATETIME()
                                        FROM form_field_options AS ffo
                                        INNER JOIN form_fields AS ff
                                            ON ff.id = ffo.form_field_id
                                        WHERE
                                            ffo.field_option_id = @finalOptionIdInactive
                                            AND ffo.form_field_id = @finalFormFieldIdInactive
                                            AND ff.id = @finalFormFieldIdInactive;
                                    END;
                                END;
                            END;
                        END;
                    END
                    ELSE
                    BEGIN
                        /* SetFormFieldOptions defaults active=false here. */
                        SET @finalOptionValue = CASE
                            WHEN JSON_VALUE(@finalOptionJson, '$.active') IS NULL THEN 'false'
                            WHEN LOWER(JSON_VALUE(@finalOptionJson, '$.active')) = 'true' THEN 'true'
                            ELSE 'false'
                        END;


                        SELECT TOP (1)
                            @regularFormFieldId = ff.id
                        FROM form_fields AS ff
                        WHERE
                            ff.form_id = @taskFormId
                            AND ff.field_id = @taskFieldId
                            AND ff.active = 1;

                        SELECT TOP (1)
                            @regularOptionId = fo.id
                        FROM field_options AS fo
                        WHERE
                            fo.option_name = LOWER(@finalOptionName)
                            AND fo.active = 1;

                        IF @regularFormFieldId IS NOT NULL
                        BEGIN
                            IF NOT EXISTS (
                                SELECT 1
                                FROM form_field_options AS ffo
                                WHERE
                                    ffo.field_option_id = @regularOptionId
                                    AND ffo.form_field_id = @regularFormFieldId
                            )
                            BEGIN
                                INSERT INTO form_field_options (
                                    form_field_id,
                                    field_option_id,
                                    active,
                                    created_by
                                )
                                VALUES (
                                    @regularFormFieldId,
                                    @regularOptionId,
                                    1,
                                    @userId
                                );
                            END;

                            UPDATE ffo
                            SET
                                active = CASE WHEN @finalOptionValue = 'true' THEN 1 ELSE 0 END,
                                created_by = @userId,
                                changed_at = SYSDATETIME()
                            FROM form_field_options AS ffo
                            INNER JOIN form_fields AS ff
                                ON ff.id = ffo.form_field_id
                            WHERE
                                ffo.field_option_id = @regularOptionId
                                AND ffo.form_field_id = @regularFormFieldId
                                AND ff.id = @regularFormFieldId;
                        END;
                    END;
                END;
            END;
        END;
    END;
END TRY
BEGIN CATCH
    THROW;
END CATCH;
