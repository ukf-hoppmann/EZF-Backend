SET NOCOUNT ON;
SET XACT_ABORT ON;

BEGIN TRY
    DECLARE @username NVARCHAR(256) = @p1;
    DECLARE @datasetJson NVARCHAR(MAX) = @p2;
    DECLARE @userId UNIQUEIDENTIFIER;
    DECLARE @patientId UNIQUEIDENTIFIER;
    DECLARE @processId UNIQUEIDENTIFIER;
    DECLARE @processValueId UNIQUEIDENTIFIER;
    DECLARE @affectedRows BIGINT = 0;

    /* -------------------------------------------------------------
       1. Resolve authenticated user exactly as legacy QueryUserByName.
       ------------------------------------------------------------- */
    SELECT TOP (1)
        @userId = u.id
    FROM users AS u
    WHERE u.username LIKE (@username + '%')
    ORDER BY u.id;

    IF @userId IS NULL
    BEGIN
        THROW 51100, 'Authenticated user was not found.', 1;
    END;

    IF ISJSON(@datasetJson) <> 1
    BEGIN
        THROW 51101, 'Dataset import payload is not valid JSON.', 1;
    END;

    IF JSON_QUERY(@datasetJson, '$.process') IS NULL
    BEGIN
        THROW 51102, 'Dataset import payload does not contain a process object.', 1;
    END;

    /* -------------------------------------------------------------
       2. Resolve optional createdBy user from the imported patient.
          Legacy behavior: if createdBy exists and is unknown, create it;
          otherwise the authenticated import user owns the patient change.
       ------------------------------------------------------------- */
    DECLARE @creatorId UNIQUEIDENTIFIER;
    DECLARE @creatorJson NVARCHAR(MAX) = JSON_QUERY(@datasetJson, '$.createdBy');

    IF @creatorJson IS NOT NULL
    BEGIN
        SET @creatorId = TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@creatorJson, '$.id'));
        IF @creatorId IS NULL
        BEGIN
            THROW 51103, 'createdBy.id is not a valid UUID.', 1;
        END;

        IF NOT EXISTS (SELECT 1 FROM users WHERE id = @creatorId)
        BEGIN
            DECLARE @creatorUsername NVARCHAR(256) = JSON_VALUE(@creatorJson, '$.username');
            DECLARE @creatorFirstName NVARCHAR(256) = COALESCE(JSON_VALUE(@creatorJson, '$.first_name'), '');
            DECLARE @creatorLastName NVARCHAR(256) = COALESCE(JSON_VALUE(@creatorJson, '$.last_name'), '');
            DECLARE @creatorApiKey NVARCHAR(256) = JSON_VALUE(@creatorJson, '$.api_key');
            DECLARE @creatorUsernameKey NVARCHAR(255);

            IF @creatorUsername IS NULL OR LTRIM(RTRIM(@creatorUsername)) = ''
            BEGIN
                THROW 51104, 'createdBy.username is missing.', 1;
            END;

            SET @creatorUsernameKey =
                LEFT(@creatorUsername, CHARINDEX(N',', @creatorUsername + N',') - 1);

            UPDATE users
            SET
                username = @creatorUsername,
                first_name = @creatorFirstName,
                last_name = @creatorLastName,
                api_key = @creatorApiKey,
                changed_at = SYSDATETIME()
            WHERE
                LEFT(username, CHARINDEX(N',', username + N',') - 1)
                    COLLATE Latin1_General_100_CI_AS = @creatorUsernameKey COLLATE Latin1_General_100_CI_AS
                AND first_name = @creatorFirstName
                AND last_name = @creatorLastName;

            IF @@ROWCOUNT = 0
            BEGIN
                INSERT INTO users (
                    id, username, first_name, last_name, api_key, created_by
                )
                VALUES (
                    @creatorId, @creatorUsername, @creatorFirstName,
                    @creatorLastName, @creatorApiKey, @userId
                );
                SET @affectedRows += @@ROWCOUNT;
            END;
        END;
    END
    ELSE
    BEGIN
        SET @creatorId = @userId;
    END;

    /* -------------------------------------------------------------
       3. Patient import.
       ------------------------------------------------------------- */
    DECLARE @patientJson NVARCHAR(MAX) = @datasetJson;
    IF JSON_VALUE(@patientJson, '$.id') IS NOT NULL
       AND TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@patientJson, '$.id')) IS NULL
    BEGIN
        THROW 51114, 'Patient ID is not a valid UUID.', 1;
    END;

    DECLARE @inputPatientId UNIQUEIDENTIFIER = TRY_CONVERT(
        UNIQUEIDENTIFIER,
        JSON_VALUE(@patientJson, '$.id')
    );
    DECLARE @hospitalId NVARCHAR(256) = JSON_VALUE(@patientJson, '$.primary_hospital_id');
    DECLARE @firstName NVARCHAR(256) = JSON_VALUE(@patientJson, '$.first_name');
    DECLARE @lastName NVARCHAR(256) = JSON_VALUE(@patientJson, '$.last_name');
    DECLARE @rawDob NVARCHAR(100) = JSON_VALUE(@patientJson, '$.date_of_birth');
    DECLARE @dob DATE;
    DECLARE @sex NVARCHAR(1) = LOWER(JSON_VALUE(@patientJson, '$.sex'));

    IF @firstName IS NULL OR @lastName IS NULL
    BEGIN
        THROW 51105, 'Patient first_name and last_name are required.', 1;
    END;

    IF @hospitalId IS NULL OR LTRIM(RTRIM(@hospitalId)) = ''
    BEGIN
        THROW 51106, 'primary_hospital_id is missing.', 1;
    END;

    IF @sex NOT IN ('m', 'f', 'u')
    BEGIN
        THROW 51107, 'Patient sex must be one of m, f or u.', 1;
    END;

    IF @rawDob IS NULL OR LTRIM(RTRIM(@rawDob)) = ''
    BEGIN
        THROW 51109, 'Invalid date.', 1;
    END;

    IF LEN(@rawDob) = 10
    BEGIN
        SET @dob = TRY_CONVERT(DATE, @rawDob, 23);
    END
    ELSE IF RIGHT(@rawDob, 1) = 'Z'
    BEGIN
        SET @dob = TRY_CONVERT(
            DATE,
            TRY_CONVERT(DATETIMEOFFSET(7), @rawDob, 127)
        );
    END
    ELSE
    BEGIN
        SET @dob = NULL;
    END;

    IF @dob IS NULL
    BEGIN
        THROW 51109, 'Invalid date.', 1;
    END;

    SELECT TOP (1)
        @patientId = p.id
    FROM patients AS p
    WHERE p.primary_hospital_id = @hospitalId
    ORDER BY p.id;

    IF @patientId IS NULL
    BEGIN
        SET @patientId = COALESCE(@inputPatientId, NEWID());

        INSERT INTO patients (
            id,
            first_name,
            last_name,
            primary_hospital_id,
            date_of_birth,
            sex,
            created_by
        )
        VALUES (
            @patientId,
            @firstName,
            @lastName,
            @hospitalId,
            @dob,
            @sex,
            @creatorId
        );
        SET @affectedRows += @@ROWCOUNT;
    END
    ELSE
    BEGIN
        UPDATE patients
        SET
            first_name = @firstName,
            last_name = @lastName,
            primary_hospital_id = @hospitalId,
            date_of_birth = @dob,
            sex = @sex,
            created_by = @creatorId,
            changed_at = SYSDATETIME()
        WHERE id = @patientId;
        SET @affectedRows += @@ROWCOUNT;
    END;

    /* -------------------------------------------------------------
       4. Resolve process definition.
       ------------------------------------------------------------- */
    DECLARE @processJson NVARCHAR(MAX) = JSON_QUERY(@datasetJson, '$.process');

    IF JSON_QUERY(@processJson, '$.forms') IS NULL
    BEGIN
        THROW 51112, 'Process dataset does not contain a forms array.', 1;
    END;
    DECLARE @processName NVARCHAR(255) = JSON_VALUE(@processJson, '$.process_name');
    IF JSON_VALUE(@processJson, '$.process_id') IS NOT NULL
       AND TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@processJson, '$.process_id')) IS NULL
    BEGIN
        THROW 51115, 'Process ID is not a valid UUID.', 1;
    END;

    DECLARE @inputProcessId UNIQUEIDENTIFIER = TRY_CONVERT(
        UNIQUEIDENTIFIER,
        JSON_VALUE(@processJson, '$.process_id')
    );
    DECLARE @existingProcessId UNIQUEIDENTIFIER;

    IF @processName IS NULL OR LTRIM(RTRIM(@processName)) = ''
    BEGIN
        THROW 51109, 'Process name is missing.', 1;
    END;

    SELECT TOP (1)
        @existingProcessId = p.id
    FROM processes AS p
    WHERE p.process_name = @processName
      AND p.active = 1
    ORDER BY p.id;

    IF @existingProcessId IS NOT NULL
    BEGIN
        IF @inputProcessId IS NOT NULL AND @existingProcessId <> @inputProcessId
        BEGIN
            THROW 51110, 'Process name already exists with a different ID.', 1;
        END;
        SET @processId = @existingProcessId;
    END
    ELSE
    BEGIN
        SET @processId = COALESCE(@inputProcessId, NEWID());

        IF EXISTS (
            SELECT 1
            FROM processes
            WHERE id = @processId
              AND process_name <> @processName
              AND active = 1
        )
        BEGIN
            THROW 51111, 'Process ID already belongs to another active process.', 1;
        END;

        INSERT INTO processes (
            id,
            process_name,
            created_by,
            active
        )
        VALUES (
            @processId,
            @processName,
            @userId,
            1
        );
        SET @affectedRows += @@ROWCOUNT;
    END;

    /* -------------------------------------------------------------
       5. Process value. DatasetImporter uses loading=true. It queries all
          active values for the patient/process, reuses the requested value
          when present, otherwise creates the requested/new ID.
          The legacy loading=true path then updates current_step to the
          existing DB value (therefore retaining the current step).
       ------------------------------------------------------------- */
    IF JSON_VALUE(@processJson, '$.process_value_id') IS NOT NULL
       AND TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@processJson, '$.process_value_id')) IS NULL
    BEGIN
        THROW 51113, 'Process value ID is not a valid UUID.', 1;
    END;

    SET @processValueId = TRY_CONVERT(
        UNIQUEIDENTIFIER,
        JSON_VALUE(@processJson, '$.process_value_id')
    );

    IF @processValueId IS NULL
    BEGIN
        SET @processValueId = NEWID();
    END;

    DECLARE @existingProcessValueId UNIQUEIDENTIFIER;
    DECLARE @existingProcessValueStep INT;

    SELECT TOP (1)
        @existingProcessValueId = pv.id,
        @existingProcessValueStep = pv.current_step
    FROM process_values AS pv
    WHERE pv.patient_id = @patientId
      AND pv.process_id = @processId
      AND pv.active = 1
      AND pv.id = @processValueId
    ORDER BY pv.id;

    IF @existingProcessValueId = @processValueId
    BEGIN
        SET @processValueId = @existingProcessValueId;
        UPDATE process_values
        SET current_step = @existingProcessValueStep,
            created_by = @userId,
            changed_at = SYSDATETIME()
        WHERE id = @processValueId
          AND patient_id = @patientId
          AND process_id = @processId
          AND active = 1;
        SET @affectedRows += @@ROWCOUNT;
    END
    ELSE
    BEGIN
        DECLARE @rawProcessCreatedAt NVARCHAR(100) = JSON_VALUE(@processJson, '$.created_at');
        DECLARE @processCreatedAt DATETIME2(7) = NULL;

        IF @rawProcessCreatedAt IS NOT NULL AND LTRIM(RTRIM(@rawProcessCreatedAt)) <> ''
        BEGIN
            SET @processCreatedAt = TRY_CONVERT(DATETIME2(7), @rawProcessCreatedAt, 121);
            IF @processCreatedAt IS NULL
            BEGIN
                THROW 51119, 'Process created_at is not a valid database timestamp.', 1;
            END;
        END;

        INSERT INTO process_values (
            id,
            patient_id,
            process_id,
            current_step,
            active,
            created_by,
            created_at
        )
        VALUES (
            @processValueId,
            @patientId,
            @processId,
            1,
            1,
            @userId,
            COALESCE(@processCreatedAt, CONVERT(DATETIME, SYSUTCDATETIME()))
        );
        SET @affectedRows += @@ROWCOUNT;
    END;

    /* -------------------------------------------------------------
       Work queues for the recursive form/field graph.
       ------------------------------------------------------------- */
    DECLARE @FormQueue TABLE (
        queue_id BIGINT IDENTITY(1,1) NOT NULL PRIMARY KEY,
        form_json NVARCHAR(MAX) NOT NULL,
        form_id UNIQUEIDENTIFIER NULL,
        form_value_id UNIQUEIDENTIFIER NULL,
        parent_form_id UNIQUEIDENTIFIER NULL,
        parent_queue_id BIGINT NULL,
        parent_form_value_id UNIQUEIDENTIFIER NULL,
        parent_field_id UNIQUEIDENTIFIER NULL,
        child_form_value_id UNIQUEIDENTIFIER NULL,
        is_root BIT NOT NULL,
        processed BIT NOT NULL DEFAULT 0
    );

    DECLARE @FieldQueue TABLE (
        queue_id BIGINT IDENTITY(1,1) NOT NULL PRIMARY KEY,
        form_queue_id BIGINT NOT NULL,
        form_id UNIQUEIDENTIFIER NOT NULL,
        form_value_id UNIQUEIDENTIFIER NOT NULL,
        field_id UNIQUEIDENTIFIER NOT NULL,
        field_type NVARCHAR(64) NOT NULL,
        field_json NVARCHAR(MAX) NOT NULL
    );

    DECLARE @ChildFieldMap TABLE (
        parent_form_id UNIQUEIDENTIFIER NOT NULL,
        parent_field_id UNIQUEIDENTIFIER NOT NULL,
        child_form_id UNIQUEIDENTIFIER NOT NULL,
        child_field_id UNIQUEIDENTIFIER NOT NULL,
        child_queue_id BIGINT NOT NULL,
        PRIMARY KEY (
            parent_form_id,
            parent_field_id,
            child_form_id,
            child_field_id,
            child_queue_id
        )
    );

    INSERT INTO @FormQueue (
        form_json,
        is_root
    )
    SELECT
        [value],
        1
    FROM OPENJSON(@processJson, '$.forms');

    /* -------------------------------------------------------------
       6. Phase 1: process all form/field definitions and create all
          form instances/relations. Child forms are appended to the queue.
       ------------------------------------------------------------- */
    DECLARE @queueId BIGINT;
    DECLARE @formJson NVARCHAR(MAX);
    DECLARE @formId UNIQUEIDENTIFIER;
    DECLARE @formValueId UNIQUEIDENTIFIER;
    DECLARE @parentFormId UNIQUEIDENTIFIER;
    DECLARE @parentQueueId BIGINT;
    DECLARE @parentFormValueId UNIQUEIDENTIFIER;
    DECLARE @parentFieldId UNIQUEIDENTIFIER;
    DECLARE @childFormValueId UNIQUEIDENTIFIER;
    DECLARE @isRoot BIT;
    DECLARE @formName NVARCHAR(255);
    DECLARE @formLabel NVARCHAR(255);
    DECLARE @formPosition INT;
    DECLARE @formActive BIT;
    DECLARE @inputFormId UNIQUEIDENTIFIER;
    DECLARE @rawFormCreatedAt NVARCHAR(100);
    DECLARE @formCreatedAt DATETIME2(7);

    WHILE EXISTS (SELECT 1 FROM @FormQueue WHERE processed = 0)
    BEGIN
        SELECT TOP (1)
            @queueId = queue_id,
            @formJson = form_json,
            @formId = form_id,
            @formValueId = form_value_id,
            @parentFormId = parent_form_id,
            @parentQueueId = parent_queue_id,
            @parentFormValueId = parent_form_value_id,
            @parentFieldId = parent_field_id,
            @childFormValueId = child_form_value_id,
            @isRoot = is_root
        FROM @FormQueue
        WHERE processed = 0
        ORDER BY queue_id;

        SET @formName = JSON_VALUE(@formJson, '$.form_name');
        SET @formLabel = COALESCE(JSON_VALUE(@formJson, '$.form_label'), @formName);
        SET @formPosition = COALESCE(
            TRY_CONVERT(INT, JSON_VALUE(@formJson, '$.form_position')),
            0
        );
        SET @formActive = COALESCE(TRY_CONVERT(BIT, JSON_VALUE(@formJson, '$.active')), 1);
        IF JSON_VALUE(@formJson, '$.form_id') IS NOT NULL
           AND TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@formJson, '$.form_id')) IS NULL
        BEGIN
            THROW 51116, 'Form ID is not a valid UUID.', 1;
        END;
        SET @inputFormId = TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@formJson, '$.form_id'));

        SET @rawFormCreatedAt = JSON_VALUE(@formJson, '$.created_at');
        SET @formCreatedAt = NULL;

        IF @formName IS NULL OR LTRIM(RTRIM(@formName)) = ''
        BEGIN
            THROW 51120, 'Form name is missing.', 1;
        END;

        IF @rawFormCreatedAt IS NOT NULL AND LTRIM(RTRIM(@rawFormCreatedAt)) <> ''
        BEGIN
            SET @formCreatedAt = TRY_CONVERT(DATETIME2(7), @rawFormCreatedAt, 121);
            IF @formCreatedAt IS NULL
            BEGIN
                THROW 51122, 'Form created_at is not a valid database timestamp.', 1;
            END;
        END;

        SELECT TOP (1)
            @formId = f.id
        FROM forms AS f
        WHERE f.form_name = @formName
          AND f.active = 1
        ORDER BY f.id;

        IF @formId IS NULL
        BEGIN
            SET @formId = COALESCE(@inputFormId, NEWID());
        END;

        IF NOT EXISTS (SELECT 1 FROM forms WHERE id = @formId)
        BEGIN
            INSERT INTO forms (
                id,
                form_name,
                form_label,
                active,
                created_by
            )
            VALUES (
                @formId,
                @formName,
                @formLabel,
                @formActive,
                @userId
            );
            SET @affectedRows += @@ROWCOUNT;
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
            WHERE id = @formId
              AND (
                    form_name <> @formName
                    OR form_label <> @formLabel
                    OR active <> @formActive
                  );
            SET @affectedRows += @@ROWCOUNT;
        END;

        IF @isRoot = 1
        BEGIN
            SET @formValueId = NULL;

            SELECT TOP (1)
                @formValueId = fv.id
            FROM form_values AS fv
            WHERE fv.patient_id = @patientId
              AND fv.process_value_id = @processValueId
              AND fv.form_id = @formId
              AND fv.active = 1
              AND (
                    NOT EXISTS (
                        SELECT 1 FROM form_form_values AS ffv
                        WHERE ffv.form_value_id = fv.id
                           OR ffv.child_form_value_id = fv.id
                    )
                    OR (
                        EXISTS (SELECT 1 FROM form_form_values AS ffv WHERE ffv.form_value_id = fv.id)
                        AND NOT EXISTS (SELECT 1 FROM form_form_values AS ffv2 WHERE ffv2.child_form_value_id = fv.id)
                    )
                  )
            ORDER BY fv.id;

            IF @formValueId IS NULL
            BEGIN
                DECLARE @insertedRootValue TABLE (id UNIQUEIDENTIFIER NOT NULL);

                INSERT INTO form_values (
                    process_value_id,
                    form_id,
                    patient_id,
                    active,
                    created_by,
                    created_at
                )
                OUTPUT INSERTED.id INTO @insertedRootValue(id)
                VALUES (
                    @processValueId,
                    @formId,
                    @patientId,
                    1,
                    @userId,
                    COALESCE(@formCreatedAt, CONVERT(DATETIME, SYSUTCDATETIME()))
                );
                SET @affectedRows += @@ROWCOUNT;

                SELECT TOP (1) @formValueId = id FROM @insertedRootValue;
            END;
        END
        ELSE
        BEGIN
            SET @formValueId = @childFormValueId;
            IF @formValueId IS NULL
            BEGIN
                SET @formValueId = @parentFormValueId;
            END;
            IF @formValueId IS NULL AND @parentQueueId IS NOT NULL
            BEGIN
                SELECT @formValueId = form_value_id
                FROM @FormQueue
                WHERE queue_id = @parentQueueId;
            END;

            IF @childFormValueId IS NOT NULL
            BEGIN
                IF @parentFormId IS NOT NULL AND @parentFormValueId IS NOT NULL
                   AND NOT EXISTS (
                        SELECT 1
                        FROM form_values
                        WHERE id = @parentFormValueId
                          AND form_id = @parentFormId
                          AND process_value_id = @processValueId
                          AND patient_id = @patientId
                          AND active = 1
                   )
                BEGIN
                    THROW 51123, 'Parent form value was not found for the parent form.', 1;
                END;

                IF NOT EXISTS (
                    SELECT 1
                    FROM form_values
                    WHERE id = @childFormValueId
                      AND form_id = @formId
                      AND process_value_id = @processValueId
                      AND patient_id = @patientId
                      AND active = 1
                )
                BEGIN
                    INSERT INTO form_values (
                        id,
                        form_id,
                        process_value_id,
                        patient_id,
                        created_by,
                        active
                    )
                    VALUES (
                        @childFormValueId,
                        @formId,
                        @processValueId,
                        @patientId,
                        @userId,
                        1
                    );
                    SET @affectedRows += @@ROWCOUNT;
                END;

                IF @parentFieldId IS NOT NULL AND @parentFormId IS NOT NULL
                BEGIN
                    IF NOT EXISTS (
                        SELECT 1
                        FROM form_form_values
                        WHERE form_value_id = @parentFormValueId
                          AND child_form_value_id = @childFormValueId
                          AND field_id = @parentFieldId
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
                            COALESCE(@parentFormValueId, @formValueId),
                            @childFormValueId,
                            @parentFieldId,
                            @userId,
                            1
                        );
                        SET @affectedRows += @@ROWCOUNT;
                    END
                    ELSE
                    BEGIN
                        UPDATE form_form_values
                        SET active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE form_value_id = COALESCE(@parentFormValueId, @formValueId)
                          AND child_form_value_id = @childFormValueId
                          AND field_id = @parentFieldId
                          AND active = 1;
                        SET @affectedRows += @@ROWCOUNT;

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
                            COALESCE(@parentFormValueId, @formValueId),
                            @childFormValueId,
                            @parentFieldId,
                            @userId,
                            1,
                            SYSDATETIME(),
                            SYSDATETIME()
                        );
                        SET @affectedRows += @@ROWCOUNT;
                    END;
                END;
            END;

            IF @formValueId IS NULL
            BEGIN
                THROW 51123, 'Child form value could not be resolved.', 1;
            END;
        END;

        UPDATE @FormQueue
        SET
            form_id = @formId,
            form_value_id = @formValueId,
            processed = 1
        WHERE queue_id = @queueId;

        IF @isRoot = 1
        BEGIN
            IF NOT EXISTS (
                SELECT 1 FROM process_forms
                WHERE process_id = @processId
                  AND form_id = @formId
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
                    @processId,
                    @formId,
                    @formPosition,
                    @formActive,
                    @userId
                );
                SET @affectedRows += @@ROWCOUNT;
            END
            ELSE
            BEGIN
                UPDATE process_forms
                SET form_position = @formPosition,
                    active = @formActive,
                    created_by = @userId,
                    changed_at = SYSDATETIME()
                WHERE process_id = @processId
                  AND form_id = @formId
                  AND (form_position <> @formPosition OR active <> @formActive);
                SET @affectedRows += @@ROWCOUNT;
            END;
        END;

        /* ---------------------------------------------------------
           Fields of current form.
           --------------------------------------------------------- */
        DECLARE @fieldIndex INT;
        DECLARE @fieldJson NVARCHAR(MAX);
        DECLARE @fieldId UNIQUEIDENTIFIER;
        DECLARE @inputFieldId UNIQUEIDENTIFIER;
        DECLARE @fieldName NVARCHAR(255);
        DECLARE @fieldLabel NVARCHAR(255);
        DECLARE @fieldType NVARCHAR(64);
        DECLARE @fieldKind NVARCHAR(64);
        DECLARE @fieldAbbreviation NVARCHAR(255);
        DECLARE @fieldActive BIT;
        DECLARE @existingFieldId UNIQUEIDENTIFIER;

        DECLARE field_cursor CURSOR LOCAL FAST_FORWARD FOR
            SELECT TRY_CONVERT(INT, [key]), [value]
            FROM OPENJSON(@formJson, '$.form_fields');

        OPEN field_cursor;
        FETCH NEXT FROM field_cursor INTO @fieldIndex, @fieldJson;

        WHILE @@FETCH_STATUS = 0
        BEGIN
            SET @fieldId = NULL;
            SET @existingFieldId = NULL;
            SET @fieldName = JSON_VALUE(@fieldJson, '$.field_name');
            SET @fieldLabel = COALESCE(JSON_VALUE(@fieldJson, '$.field_label'), @fieldName);
            SET @fieldType = JSON_VALUE(@fieldJson, '$.field_type');
            IF @fieldType IS NULL OR LTRIM(RTRIM(@fieldType)) = ''
            BEGIN
                THROW 51118, 'Field type is missing.', 1;
            END;
            SET @fieldKind = UPPER(@fieldType);
            SET @fieldAbbreviation = COALESCE(
                JSON_VALUE(@fieldJson, '$.field_abbreviation'),
                CONVERT(NVARCHAR(36), NEWID())
            );
            SET @fieldActive = COALESCE(TRY_CONVERT(BIT, JSON_VALUE(@fieldJson, '$.active')), 1);
            IF JSON_VALUE(@fieldJson, '$.field_id') IS NOT NULL
               AND TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@fieldJson, '$.field_id')) IS NULL
            BEGIN
                THROW 51117, 'Field ID is not a valid UUID.', 1;
            END;
            SET @inputFieldId = TRY_CONVERT(
                UNIQUEIDENTIFIER,
                JSON_VALUE(@fieldJson, '$.field_id')
            );

            IF @fieldName IS NULL OR LTRIM(RTRIM(@fieldName)) = ''
            BEGIN
                THROW 51118, 'Field name is missing.', 1;
            END;

            SELECT TOP (1)
                @existingFieldId = f.id
            FROM fields AS f
            WHERE f.field_name = @fieldName
              AND f.field_type = @fieldType
              AND f.active = 1
            ORDER BY f.id;

            SET @fieldId = COALESCE(@existingFieldId, @inputFieldId, NEWID());

            IF NOT EXISTS (SELECT 1 FROM fields WHERE id = @fieldId)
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
                    @fieldId,
                    @fieldName,
                    @fieldLabel,
                    @fieldAbbreviation,
                    @fieldType,
                    @fieldActive,
                    @userId
                );
                SET @affectedRows += @@ROWCOUNT;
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
                WHERE id = @fieldId
                  AND (
                        field_name <> @fieldName
                        OR field_label <> @fieldLabel
                        OR active <> @fieldActive
                      );
                SET @affectedRows += @@ROWCOUNT;
            END;

            IF NOT EXISTS (
                SELECT 1 FROM form_fields
                WHERE form_id = @formId
                  AND field_id = @fieldId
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
                    @formId,
                    @fieldId,
                    @fieldIndex,
                    @fieldActive,
                    @userId
                );
                SET @affectedRows += @@ROWCOUNT;
            END
            ELSE
            BEGIN
                UPDATE form_fields
                SET field_position = @fieldIndex,
                    active = @fieldActive,
                    created_by = @userId,
                    changed_at = SYSDATETIME()
                WHERE form_id = @formId
                  AND field_id = @fieldId
                  AND (field_position <> @fieldIndex OR active <> @fieldActive);
                SET @affectedRows += @@ROWCOUNT;
            END;

            DECLARE @fieldOptionJson NVARCHAR(MAX);
            DECLARE @fieldOptionName NVARCHAR(256);
            DECLARE @fieldOptionId UNIQUEIDENTIFIER;
            DECLARE @fieldOptionInputId UNIQUEIDENTIFIER;
            DECLARE @fieldOptionActive BIT;
            DECLARE @fieldOptionOnJson NVARCHAR(MAX);
            DECLARE @fieldOptionType NVARCHAR(256);
            DECLARE @fieldOptionValue NVARCHAR(16);
            DECLARE @fieldOptionAttributesJson NVARCHAR(MAX);

            DECLARE field_option_cursor CURSOR LOCAL FAST_FORWARD FOR
                SELECT [value]
                FROM OPENJSON(@fieldJson, '$.field_options');

            OPEN field_option_cursor;
            FETCH NEXT FROM field_option_cursor INTO @fieldOptionJson;

            WHILE @@FETCH_STATUS = 0
            BEGIN
                SET @fieldOptionName = LOWER(COALESCE(JSON_VALUE(@fieldOptionJson, '$.option'), ''));
                DECLARE @fieldOptionRawId NVARCHAR(64) = JSON_VALUE(@fieldOptionJson, '$.id');
                IF @fieldOptionRawId IS NULL
                   OR TRY_CONVERT(UNIQUEIDENTIFIER, @fieldOptionRawId) IS NULL
                BEGIN
                    THROW 51135, 'Field option id is missing or invalid.', 1;
                END;
                SET @fieldOptionInputId = TRY_CONVERT(
                    UNIQUEIDENTIFIER,
                    @fieldOptionRawId
                );
                SET @fieldOptionActive = COALESCE(
                    TRY_CONVERT(BIT, JSON_VALUE(@fieldOptionJson, '$.active')),
                    1
                );
                SET @fieldOptionType = UPPER(@fieldOptionName);
                SET @fieldOptionOnJson = JSON_QUERY(@fieldOptionJson, '$.value.active');

                IF @fieldOptionType = 'CHILD_FORMVALUE_LABEL'
                BEGIN
                    IF JSON_QUERY(@fieldOptionJson, '$.value') IS NULL
                    BEGIN
                        THROW 51133, 'CHILD_FORMVALUE_LABEL field option requires a value object.', 1;
                    END;
                    SET @fieldOptionActive = CASE
                        WHEN @fieldOptionOnJson IS NULL OR NOT EXISTS (SELECT 1 FROM OPENJSON(@fieldOptionOnJson))
                        THEN 0 ELSE 1 END;
                END;

                IF @fieldOptionName <> ''
                BEGIN
                    SET @fieldOptionId = NULL;
                    SELECT TOP (1)
                        @fieldOptionId = fo.id
                    FROM field_options AS fo
                    WHERE fo.option_name = @fieldOptionName
                      AND fo.active = 1
                    ORDER BY fo.id;

                    IF @fieldOptionId IS NULL
                    BEGIN
                        SET @fieldOptionId = COALESCE(@fieldOptionInputId, NEWID());
                        INSERT INTO field_options (
                            id,
                            option_name,
                            active,
                            created_by
                        )
                        VALUES (
                            @fieldOptionId,
                            @fieldOptionName,
                            1,
                            @userId
                        );
                        SET @affectedRows += @@ROWCOUNT;
                    END;

                    /* Attributes belong to the shared option definition. Missing
                       attributes preserve existing rows; an explicit [] clears them. */
                    SET @fieldOptionAttributesJson = JSON_QUERY(@fieldOptionJson, '$.attributes');
                    IF EXISTS (
                        SELECT 1
                        FROM OPENJSON(@fieldOptionJson)
                        WHERE [key] = 'attributes' AND [type] <> 0
                    )
                    BEGIN
                        IF NOT EXISTS (
                            SELECT 1
                            FROM OPENJSON(@fieldOptionJson)
                            WHERE [key] = 'attributes' AND [type] = 4
                        )
                        THROW 51280, 'Field option attributes must be a JSON array.', 1;

                        IF EXISTS (
                            SELECT 1
                            FROM OPENJSON(@fieldOptionAttributesJson)
                            WHERE [type] <> 5
                        )
                            THROW 51281, 'Each field option attribute must be a JSON object.', 1;

                        IF EXISTS (
                            SELECT 1
                            FROM OPENJSON(@fieldOptionAttributesJson) AS attribute_item
                            WHERE NOT EXISTS (
                                SELECT 1
                                FROM OPENJSON(attribute_item.[value]) AS attribute_property
                                WHERE attribute_property.[key] = 'attribute'
                                  AND attribute_property.[type] = 1
                            )
                        )
                            THROW 51282, 'Field option attribute object requires a string attribute property.', 1;

                        IF EXISTS (
                            SELECT 1
                            FROM OPENJSON(@fieldOptionAttributesJson) AS attribute_item
                            CROSS APPLY OPENJSON(attribute_item.[value]) AS attribute_property
                            WHERE attribute_property.[key] = 'id'
                              AND attribute_property.[type] <> 0
                              AND (attribute_property.[type] <> 1 OR TRY_CONVERT(UNIQUEIDENTIFIER, attribute_property.[value]) IS NULL)
                        )
                            THROW 51283, 'Field option attribute id must be a valid UUID when provided.', 1;

                        IF EXISTS (
                            SELECT 1
                            FROM OPENJSON(@fieldOptionAttributesJson) AS attribute_item
                            CROSS APPLY OPENJSON(attribute_item.[value]) AS attribute_property
                            WHERE attribute_property.[key] = 'active'
                              AND attribute_property.[type] <> 0
                              AND attribute_property.[type] <> 3
                        )
                            THROW 51284, 'Field option attribute active must be a JSON boolean when provided.', 1;

                        IF EXISTS (
                            SELECT 1
                            FROM OPENJSON(@fieldOptionAttributesJson) AS attribute_item
                            CROSS APPLY (VALUES (JSON_VALUE(attribute_item.[value], '$.attribute'))) AS attribute_value(option_attribute)
                            WHERE
                                DATALENGTH(CONVERT(VARCHAR(MAX), attribute_value.option_attribute)) > 256
                                OR DATALENGTH(CONVERT(NVARCHAR(MAX), CONVERT(VARCHAR(MAX), attribute_value.option_attribute))) <> DATALENGTH(attribute_value.option_attribute)
                                OR CONVERT(NVARCHAR(MAX), CONVERT(VARCHAR(MAX), attribute_value.option_attribute)) COLLATE Latin1_General_100_BIN2
                                    <> attribute_value.option_attribute COLLATE Latin1_General_100_BIN2
                        )
                            THROW 51285, 'Field option attributes must be losslessly representable in VARCHAR(256).', 1;

                        DELETE FROM field_option_attributes
                        WHERE field_option_id = @fieldOptionId;
                        SET @affectedRows += @@ROWCOUNT;

                        INSERT INTO field_option_attributes (
                            id,
                            field_option_id,
                            option_attribute,
                            active,
                            created_by
                        )
                        SELECT
                            COALESCE(TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(attribute_item.[value], '$.id')), NEWID()),
                            @fieldOptionId,
                            JSON_VALUE(attribute_item.[value], '$.attribute'),
                            CASE WHEN LOWER(JSON_VALUE(attribute_item.[value], '$.active')) = 'false' THEN CONVERT(BIT, 0)
                                 ELSE CONVERT(BIT, 1) END,
                            @userId
                        FROM OPENJSON(@fieldOptionAttributesJson) AS attribute_item;
                        SET @affectedRows += @@ROWCOUNT;
                    END;

                    IF NOT EXISTS (
                        SELECT 1 FROM field_field_options
                        WHERE field_option_id = @fieldOptionId
                          AND field_id = @fieldId
                    )
                    BEGIN
                        INSERT INTO field_field_options (
                            field_option_id,
                            field_id,
                            active,
                            created_by
                        )
                        VALUES (
                            @fieldOptionId,
                            @fieldId,
                            @fieldOptionActive,
                            @userId
                        );
                        SET @affectedRows += @@ROWCOUNT;
                    END
                    ELSE
                    BEGIN
                        UPDATE field_field_options
                        SET active = @fieldOptionActive,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE field_option_id = @fieldOptionId
                          AND field_id = @fieldId
                          AND active <> @fieldOptionActive;
                        SET @affectedRows += @@ROWCOUNT;
                    END;
                END;

                FETCH NEXT FROM field_option_cursor INTO @fieldOptionJson;
            END;

            CLOSE field_option_cursor;
            DEALLOCATE field_option_cursor;

            /* Enum options. */
            IF @fieldKind = 'ENUM'
            BEGIN
                DECLARE @enumOptionJson NVARCHAR(MAX);
                DECLARE @enumOptionInputId UNIQUEIDENTIFIER;
                DECLARE @enumOptionId UNIQUEIDENTIFIER;
                DECLARE @enumOptionText NVARCHAR(256);
                DECLARE @enumPosition INT;
                DECLARE @enumActive BIT;

                DECLARE enum_option_cursor CURSOR LOCAL FAST_FORWARD FOR
                    SELECT [value]
                    FROM OPENJSON(@fieldJson, '$.enum_options');

                OPEN enum_option_cursor;
                FETCH NEXT FROM enum_option_cursor INTO @enumOptionJson;

                WHILE @@FETCH_STATUS = 0
                BEGIN
                    DECLARE @enumOptionRawId NVARCHAR(64) = JSON_VALUE(@enumOptionJson, '$.id');
                    IF @enumOptionRawId IS NOT NULL
                       AND TRY_CONVERT(UNIQUEIDENTIFIER, @enumOptionRawId) IS NULL
                    BEGIN
                        THROW 51137, 'Enum option id is invalid.', 1;
                    END;
                    SET @enumOptionInputId = TRY_CONVERT(
                        UNIQUEIDENTIFIER,
                        @enumOptionRawId
                    );
                    SET @enumOptionText = JSON_VALUE(@enumOptionJson, '$.option');
                    SET @enumPosition = TRY_CONVERT(INT, JSON_VALUE(@enumOptionJson, '$.position'));
                    SET @enumActive = COALESCE(
                        TRY_CONVERT(BIT, JSON_VALUE(@enumOptionJson, '$.active')),
                        1
                    );
                    SET @enumOptionId = NULL;

                    IF @enumPosition IS NULL
                    BEGIN
                        THROW 51118, 'Enum option is missing position.', 1;
                    END;

                    IF @enumOptionText IS NULL
                    BEGIN
                        THROW 51119, 'Enum option is missing its text.', 1;
                    END;

                    IF @enumOptionInputId IS NOT NULL
                    BEGIN
                        SELECT TOP (1)
                            @enumOptionId = eo.id
                        FROM enum_options AS eo
                        WHERE eo.id = @enumOptionInputId
                          AND eo.field_id = @fieldId
                        ORDER BY eo.id;
                    END;

                    SET @enumOptionId = COALESCE(@enumOptionId, @enumOptionInputId, NEWID());

                    IF NOT EXISTS (
                        SELECT 1 FROM enum_options
                        WHERE id = @enumOptionId
                          AND field_id = @fieldId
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
                            @enumOptionId,
                            @fieldId,
                            @enumOptionText,
                            @enumPosition,
                            1,
                            @userId
                        );
                        SET @affectedRows += @@ROWCOUNT;
                    END
                    ELSE
                    BEGIN
                        UPDATE enum_options
                        SET enum_option = @enumOptionText,
                            enum_position = @enumPosition,
                            active = @enumActive,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE id = @enumOptionId
                          AND field_id = @fieldId
                          AND (
                                enum_option <> @enumOptionText
                                OR enum_position <> @enumPosition
                                OR active <> @enumActive
                              );
                        SET @affectedRows += @@ROWCOUNT;
                    END;

                    FETCH NEXT FROM enum_option_cursor INTO @enumOptionJson;
                END;

                CLOSE enum_option_cursor;
                DEALLOCATE enum_option_cursor;
            END;

            /* Record field for phase 2/3. */
            INSERT INTO @FieldQueue (
                form_queue_id,
                form_id,
                form_value_id,
                field_id,
                field_type,
                field_json
            )
            VALUES (
                @queueId,
                @formId,
                @formValueId,
                @fieldId,
                @fieldKind,
                @fieldJson
            );

            /* FORM fields enqueue recursive child forms. */
            IF @fieldKind = 'FORM'
            BEGIN
                DECLARE @childFormJson NVARCHAR(MAX);
                DECLARE @childInputFormValueId UNIQUEIDENTIFIER;
                DECLARE @childParentFormValueId UNIQUEIDENTIFIER;

                DECLARE child_form_cursor CURSOR LOCAL FAST_FORWARD FOR
                    SELECT [value]
                    FROM OPENJSON(@fieldJson, '$.child_forms')
                    ORDER BY TRY_CONVERT(INT, [key]);

                OPEN child_form_cursor;
                FETCH NEXT FROM child_form_cursor INTO @childFormJson;

                WHILE @@FETCH_STATUS = 0
                BEGIN
                    IF JSON_VALUE(@childFormJson, '$.form_value_id') IS NOT NULL
                       AND TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@childFormJson, '$.form_value_id')) IS NULL
                    BEGIN
                        THROW 51124, 'Child form value ID is not a valid UUID.', 1;
                    END;

                    IF JSON_VALUE(@childFormJson, '$.parent_form_value_id') IS NOT NULL
                       AND TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(@childFormJson, '$.parent_form_value_id')) IS NULL
                    BEGIN
                        THROW 51134, 'Parent form value ID is not a valid UUID.', 1;
                    END;

                    SET @childInputFormValueId = TRY_CONVERT(
                        UNIQUEIDENTIFIER,
                        JSON_VALUE(@childFormJson, '$.form_value_id')
                    );
                    SET @childParentFormValueId = COALESCE(
                        TRY_CONVERT(
                            UNIQUEIDENTIFIER,
                            JSON_VALUE(@childFormJson, '$.parent_form_value_id')
                        ),
                        @formValueId
                    );

                    DECLARE @childCandidateFormId UNIQUEIDENTIFIER = TRY_CONVERT(
                        UNIQUEIDENTIFIER,
                        JSON_VALUE(@childFormJson, '$.form_id')
                    );

                    INSERT INTO @FormQueue (
                        form_json,
                        parent_form_id,
                        parent_queue_id,
                        parent_form_value_id,
                        parent_field_id,
                        child_form_value_id,
                        is_root
                    )
                    VALUES (
                        @childFormJson,
                        @formId,
                        @queueId,
                        @childParentFormValueId,
                        @fieldId,
                        @childInputFormValueId,
                        0
                    );

                    FETCH NEXT FROM child_form_cursor INTO @childFormJson;
                END;

                CLOSE child_form_cursor;
                DEALLOCATE child_form_cursor;

            END;

            FETCH NEXT FROM field_cursor INTO @fieldIndex, @fieldJson;
        END;

        CLOSE field_cursor;
        DEALLOCATE field_cursor;
    END;

    /* -------------------------------------------------------------
       7. Build child-field map now that all forms/fields have IDs.
       The queue relationship is used so nested/repeated instances do not
       accidentally resolve against the first root form definition.
       ------------------------------------------------------------- */
    INSERT INTO @ChildFieldMap (
        parent_form_id,
        parent_field_id,
        child_form_id,
        child_field_id,
        child_queue_id
    )
    SELECT DISTINCT
        parent.form_id,
        child.parent_field_id,
        child.form_id,
        child_field.field_id,
        child.queue_id
    FROM @FormQueue AS child
    INNER JOIN @FormQueue AS parent
        ON parent.queue_id = child.parent_queue_id
    INNER JOIN @FieldQueue AS child_field
        ON child_field.form_queue_id = child.queue_id
    WHERE child.is_root = 0
      AND child.parent_field_id IS NOT NULL;

    DECLARE @childQueueId BIGINT;
    DECLARE @childResolvedFormId UNIQUEIDENTIFIER;
    DECLARE @childResolvedParentFormId UNIQUEIDENTIFIER;
    DECLARE @childResolvedParentFieldId UNIQUEIDENTIFIER;

    DECLARE child_relation_cursor CURSOR LOCAL FAST_FORWARD FOR
        SELECT queue_id, form_id, parent_form_id, parent_field_id
        FROM @FormQueue
        WHERE is_root = 0
          AND parent_form_id IS NOT NULL
          AND parent_field_id IS NOT NULL;

    OPEN child_relation_cursor;
    FETCH NEXT FROM child_relation_cursor INTO
        @childQueueId,
        @childResolvedFormId,
        @childResolvedParentFormId,
        @childResolvedParentFieldId;

    WHILE @@FETCH_STATUS = 0
    BEGIN
        IF EXISTS (
            SELECT 1 FROM form_form_fields
            WHERE form_id = @childResolvedFormId
              AND field_id = @childResolvedParentFieldId
              AND active = 1
        )
        BEGIN
            UPDATE form_form_fields
            SET active = 0,
                created_by = @userId,
                changed_at = SYSDATETIME()
            WHERE form_id = @childResolvedFormId
              AND field_id = @childResolvedParentFieldId
              AND active = 1;
            SET @affectedRows += @@ROWCOUNT;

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
                @childResolvedFormId,
                @childResolvedParentFieldId,
                @userId,
                1,
                SYSDATETIME(),
                SYSDATETIME()
            );
            SET @affectedRows += @@ROWCOUNT;
        END
        ELSE
        BEGIN
            INSERT INTO form_form_fields (
                form_id,
                field_id,
                created_by,
                active
            )
            VALUES (
                @childResolvedFormId,
                @childResolvedParentFieldId,
                @userId,
                1
            );
            SET @affectedRows += @@ROWCOUNT;
        END;

        FETCH NEXT FROM child_relation_cursor INTO
            @childQueueId,
            @childResolvedFormId,
            @childResolvedParentFormId,
            @childResolvedParentFieldId;
    END;

    CLOSE child_relation_cursor;
    DEALLOCATE child_relation_cursor;

    /* -------------------------------------------------------------
       8. Apply form-field options after all child fields exist.
          This preserves the legacy ordering: child fields are known before
          CHILD_FORMVALUE_LABEL is projected to them. DatasetImporter uses
          loading=true, but the legacy helper still invokes SetFormFieldOptions;
          the SQL below therefore reapplies the incoming option states.
       ------------------------------------------------------------- */
    DECLARE @optionFormId UNIQUEIDENTIFIER;
    DECLARE @optionFieldId UNIQUEIDENTIFIER;
    DECLARE @optionFieldJson NVARCHAR(MAX);
    DECLARE @formOptionJson NVARCHAR(MAX);
    DECLARE @formOptionName NVARCHAR(256);
    DECLARE @formOptionActive BIT;
    DECLARE @formOptionChildFieldId UNIQUEIDENTIFIER;
    DECLARE @targetChildFormId UNIQUEIDENTIFIER;
    DECLARE @targetChildFormFieldRowId UNIQUEIDENTIFIER;
    DECLARE @targetOptionId UNIQUEIDENTIFIER;

    DECLARE form_option_field_cursor CURSOR LOCAL FAST_FORWARD FOR
        SELECT form_id, field_id, field_json
        FROM @FieldQueue;

    OPEN form_option_field_cursor;
    FETCH NEXT FROM form_option_field_cursor INTO
        @optionFormId,
        @optionFieldId,
        @optionFieldJson;

    WHILE @@FETCH_STATUS = 0
    BEGIN
        DECLARE form_option_cursor CURSOR LOCAL FAST_FORWARD FOR
                SELECT [value]
                FROM OPENJSON(@optionFieldJson, '$.field_options');

            OPEN form_option_cursor;
            FETCH NEXT FROM form_option_cursor INTO @formOptionJson;

            WHILE @@FETCH_STATUS = 0
            BEGIN
                SET @formOptionName = LOWER(COALESCE(JSON_VALUE(@formOptionJson, '$.option'), ''));
                SET @targetOptionId = NULL;
                SET @targetChildFormId = NULL;
                SET @targetChildFormFieldRowId = NULL;
                SET @formOptionActive = COALESCE(
                    TRY_CONVERT(BIT, JSON_VALUE(@formOptionJson, '$.active')),
                    0
                );

                SELECT TOP (1)
                    @targetOptionId = fo.id
                FROM field_options AS fo
                WHERE fo.option_name = @formOptionName
                  AND fo.active = 1
                ORDER BY fo.id;

                IF @targetOptionId IS NOT NULL
                BEGIN
                    IF @formOptionName = 'child_formvalue_label'
                    BEGIN
                        DECLARE @onFieldIdText NVARCHAR(128);
                        DECLARE @offFieldIdText NVARCHAR(128);
                        DECLARE @onJson NVARCHAR(MAX) = JSON_QUERY(@formOptionJson, '$.value.active');
                        DECLARE @offJson NVARCHAR(MAX) = JSON_QUERY(@formOptionJson, '$.value.inactive');

                        DECLARE child_on_cursor CURSOR LOCAL FAST_FORWARD FOR
                            SELECT [value]
                            FROM OPENJSON(COALESCE(@onJson, '[]'));

                        OPEN child_on_cursor;
                        FETCH NEXT FROM child_on_cursor INTO @onFieldIdText;
                        WHILE @@FETCH_STATUS = 0
                        BEGIN
                            SET @formOptionChildFieldId = TRY_CONVERT(UNIQUEIDENTIFIER, @onFieldIdText);
                            SET @targetChildFormId = NULL;
                            SET @targetChildFormFieldRowId = NULL;
                            SELECT TOP (1)
                                @targetChildFormId = cm.child_form_id
                            FROM @ChildFieldMap AS cm
                            WHERE cm.parent_form_id = @optionFormId
                              AND cm.parent_field_id = @optionFieldId
                              AND cm.child_field_id = @formOptionChildFieldId
                            ORDER BY cm.child_queue_id;

                            IF @targetChildFormId IS NOT NULL
                            BEGIN
                                SELECT TOP (1)
                                    @targetChildFormFieldRowId = ff.id
                                FROM form_fields AS ff
                                WHERE ff.form_id = @targetChildFormId
                                  AND ff.field_id = @formOptionChildFieldId
                                  AND ff.active = 1
                                ORDER BY ff.id;

                                IF @targetChildFormFieldRowId IS NOT NULL
                                BEGIN
                                    IF NOT EXISTS (
                                        SELECT 1 FROM form_field_options
                                        WHERE form_field_id = @targetChildFormFieldRowId
                                          AND field_option_id = @targetOptionId
                                    )
                                    BEGIN
                                        INSERT INTO form_field_options (
                                            form_field_id,
                                            field_option_id,
                                            active,
                                            created_by
                                        )
                                        VALUES (
                                            @targetChildFormFieldRowId,
                                            @targetOptionId,
                                            1,
                                            @userId
                                        );
                                        SET @affectedRows += @@ROWCOUNT;
                                    END
                                    ELSE
                                    BEGIN
                                        UPDATE form_field_options
                                        SET active = 1,
                                            created_by = @userId,
                                            changed_at = SYSDATETIME()
                                        WHERE form_field_id = @targetChildFormFieldRowId
                                          AND field_option_id = @targetOptionId;
                                        SET @affectedRows += @@ROWCOUNT;
                                    END;
                                END;
                            END;

                            FETCH NEXT FROM child_on_cursor INTO @onFieldIdText;
                        END;
                        CLOSE child_on_cursor;
                        DEALLOCATE child_on_cursor;

                        DECLARE child_off_cursor CURSOR LOCAL FAST_FORWARD FOR
                            SELECT [value]
                            FROM OPENJSON(COALESCE(@offJson, '[]'));

                        OPEN child_off_cursor;
                        FETCH NEXT FROM child_off_cursor INTO @offFieldIdText;
                        WHILE @@FETCH_STATUS = 0
                        BEGIN
                            SET @formOptionChildFieldId = TRY_CONVERT(UNIQUEIDENTIFIER, @offFieldIdText);
                            SET @targetChildFormId = NULL;
                            SET @targetChildFormFieldRowId = NULL;
                            SELECT TOP (1)
                                @targetChildFormId = cm.child_form_id
                            FROM @ChildFieldMap AS cm
                            WHERE cm.parent_form_id = @optionFormId
                              AND cm.parent_field_id = @optionFieldId
                              AND cm.child_field_id = @formOptionChildFieldId
                            ORDER BY cm.child_queue_id;

                            IF @targetChildFormId IS NOT NULL
                            BEGIN
                                SELECT TOP (1)
                                    @targetChildFormFieldRowId = ff.id
                                FROM form_fields AS ff
                                WHERE ff.form_id = @targetChildFormId
                                  AND ff.field_id = @formOptionChildFieldId
                                  AND ff.active = 1
                                ORDER BY ff.id;

                                IF @targetChildFormFieldRowId IS NOT NULL
                                BEGIN
                                    IF NOT EXISTS (
                                        SELECT 1 FROM form_field_options
                                        WHERE form_field_id = @targetChildFormFieldRowId
                                          AND field_option_id = @targetOptionId
                                    )
                                    BEGIN
                                        INSERT INTO form_field_options (
                                            form_field_id,
                                            field_option_id,
                                            active,
                                            created_by
                                        )
                                        VALUES (
                                            @targetChildFormFieldRowId,
                                            @targetOptionId,
                                            0,
                                            @userId
                                        );
                                        SET @affectedRows += @@ROWCOUNT;
                                    END
                                    ELSE
                                    BEGIN
                                        UPDATE form_field_options
                                        SET active = 0,
                                            created_by = @userId,
                                            changed_at = SYSDATETIME()
                                        WHERE form_field_id = @targetChildFormFieldRowId
                                          AND field_option_id = @targetOptionId;
                                        SET @affectedRows += @@ROWCOUNT;
                                    END;
                                END;
                            END;

                            FETCH NEXT FROM child_off_cursor INTO @offFieldIdText;
                        END;
                        CLOSE child_off_cursor;
                        DEALLOCATE child_off_cursor;
                    END
                    ELSE
                    BEGIN
                        DECLARE @currentFormFieldRowId UNIQUEIDENTIFIER;
                        SELECT TOP (1)
                            @currentFormFieldRowId = ff.id
                        FROM form_fields AS ff
                        WHERE ff.form_id = @optionFormId
                          AND ff.field_id = @optionFieldId
                          AND ff.active = 1
                        ORDER BY ff.id;

                        IF @currentFormFieldRowId IS NOT NULL
                        BEGIN
                            IF NOT EXISTS (
                                SELECT 1 FROM form_field_options
                                WHERE form_field_id = @currentFormFieldRowId
                                  AND field_option_id = @targetOptionId
                            )
                            BEGIN
                                INSERT INTO form_field_options (
                                    form_field_id,
                                    field_option_id,
                                    active,
                                    created_by
                                )
                                VALUES (
                                    @currentFormFieldRowId,
                                    @targetOptionId,
                                    @formOptionActive,
                                    @userId
                                );
                                SET @affectedRows += @@ROWCOUNT;
                            END
                            ELSE
                            BEGIN
                                UPDATE form_field_options
                                SET active = @formOptionActive,
                                    created_by = @userId,
                                    changed_at = SYSDATETIME()
                                WHERE form_field_id = @currentFormFieldRowId
                                  AND field_option_id = @targetOptionId;
                                SET @affectedRows += @@ROWCOUNT;
                            END;
                        END;
                    END;
                END;

                FETCH NEXT FROM form_option_cursor INTO @formOptionJson;
            END;

            CLOSE form_option_cursor;
            DEALLOCATE form_option_cursor;

        FETCH NEXT FROM form_option_field_cursor INTO
            @optionFormId,
            @optionFieldId,
            @optionFieldJson;
    END;

    CLOSE form_option_field_cursor;
    DEALLOCATE form_option_field_cursor;

    /* -------------------------------------------------------------
       9. Phase 3: scalar field values.

          IMPORTANT: the legacy DatasetImporter calls apply_value_change()
          with loading=true, but the current helper initializes `exists` to
          false and does not assign the getter result to it. Therefore the
          setter/invalidator is invoked for every field value. The actual
          legacy setter SQL then implements the real semantics:

            - no active value        -> INSERT
            - same active value      -> no-op
            - different active value -> deactivate old + INSERT new version
            - NULL / empty STR       -> deactivate active value

          This section deliberately reproduces those setter semantics instead
          of short-circuiting merely because an active row exists.
       ------------------------------------------------------------- */
    DECLARE @valueFormId UNIQUEIDENTIFIER;
    DECLARE @valueFormValueId UNIQUEIDENTIFIER;
    DECLARE @valueFieldId UNIQUEIDENTIFIER;
    DECLARE @valueFieldType NVARCHAR(64);
    DECLARE @valueFieldJson NVARCHAR(MAX);
    DECLARE @rawFieldValue NVARCHAR(MAX);
    DECLARE @fieldValueJsonType INT;
    DECLARE @uniqueEnabled BIT;
    DECLARE @integerValue BIGINT;
    DECLARE @numberValue FLOAT;
    DECLARE @booleanValue BIT;
    DECLARE @dateValue DATETIME;
    DECLARE @parsedDatetimeValue DATETIME2(7);
    DECLARE @enumValueId UNIQUEIDENTIFIER;

    DECLARE value_cursor CURSOR LOCAL FAST_FORWARD FOR
        SELECT form_id, form_value_id, field_id, field_type, field_json
        FROM @FieldQueue;

    OPEN value_cursor;
    FETCH NEXT FROM value_cursor INTO
        @valueFormId,
        @valueFormValueId,
        @valueFieldId,
        @valueFieldType,
        @valueFieldJson;

    WHILE @@FETCH_STATUS = 0
    BEGIN
        SET @fieldValueJsonType = NULL;
        SET @rawFieldValue = NULL;

        SELECT TOP (1)
            @fieldValueJsonType = [type],
            @rawFieldValue = [value]
        FROM OPENJSON(@valueFieldJson)
        WHERE [key] = 'field_value';

        SET @uniqueEnabled = CASE WHEN EXISTS (
            SELECT 1
            FROM field_options AS fo
            INNER JOIN field_field_options AS ffo
                ON ffo.field_option_id = fo.id
               AND ffo.field_id = @valueFieldId
               AND ffo.active = 1
            INNER JOIN form_field_options AS fffo
                ON fffo.field_option_id = fo.id
               AND fffo.active = 1
            INNER JOIN form_fields AS ff
                ON ff.id = fffo.form_field_id
               AND ff.form_id = @valueFormId
               AND ff.field_id = @valueFieldId
               AND ff.active = 1
            WHERE LOWER(fo.option_name) = 'unique_fieldvalue'
              AND fo.active = 1
        ) THEN 1 ELSE 0 END;

        IF @valueFieldType NOT IN ('FORM', 'UNKNOWN')
        BEGIN
            /* ----------------------------- STR ---------------------------- */
            IF @valueFieldType = 'STR'
            BEGIN
                IF @rawFieldValue IS NULL OR LTRIM(RTRIM(@rawFieldValue)) = ''
                BEGIN
                    UPDATE text_values
                    SET active = 0,
                        created_by = @userId,
                        changed_at = SYSDATETIME()
                    WHERE form_value_id = @valueFormValueId
                      AND field_id = @valueFieldId
                      AND active = 1
                      AND EXISTS (
                          SELECT 1
                          FROM form_values AS fv
                          WHERE fv.id = @valueFormValueId
                            AND fv.active = 1
                      );
                    SET @affectedRows += @@ROWCOUNT;
                END
                ELSE IF @fieldValueJsonType = 1
                BEGIN
                    IF @uniqueEnabled = 1 AND EXISTS (
                        SELECT 1
                        FROM text_values AS tv
                        INNER JOIN form_values AS fv
                            ON fv.id = tv.form_value_id
                           AND fv.active = 1
                        INNER JOIN form_fields AS ff
                            ON ff.form_id = fv.form_id
                           AND ff.field_id = @valueFieldId
                           AND ff.active = 1
                        WHERE fv.form_id = @valueFormId
                          AND CONVERT(VARBINARY(MAX), tv.[value]) = CONVERT(VARBINARY(MAX), @rawFieldValue)
                          AND tv.active = 1
                          AND tv.form_value_id <> @valueFormValueId
                    )
                    BEGIN
                        THROW 51120, 'duplicate text value', 1;
                    END;

                    IF NOT EXISTS (
                        SELECT 1
                        FROM text_values
                        WHERE form_value_id = @valueFormValueId
                          AND field_id = @valueFieldId
                          AND active = 1
                    )
                    BEGIN
                        INSERT INTO text_values (
                            form_value_id, field_id, [value], created_by, active
                        )
                        VALUES (
                            @valueFormValueId, @valueFieldId, @rawFieldValue,
                            @userId, 1
                        );
                        SET @affectedRows += @@ROWCOUNT;
                    END
                    ELSE
                    BEGIN
                        DECLARE @existingTextValue NVARCHAR(MAX);
                        SELECT TOP (1) @existingTextValue = tv.[value]
                        FROM text_values AS tv
                        WHERE tv.form_value_id = @valueFormValueId
                          AND tv.field_id = @valueFieldId
                          AND tv.active = 1;

                        IF @existingTextValue <> @rawFieldValue
                        BEGIN
                            UPDATE text_values
                            SET active = 0,
                                created_by = @userId,
                                changed_at = SYSDATETIME()
                            WHERE form_value_id = @valueFormValueId
                              AND field_id = @valueFieldId
                              AND active = 1;
                            SET @affectedRows += @@ROWCOUNT;

                            INSERT INTO text_values (
                                id, form_value_id, field_id, [value], created_by,
                                active, created_at, changed_at
                            )
                            VALUES (
                                NEWID(), @valueFormValueId, @valueFieldId,
                                @rawFieldValue, @userId, 1,
                                SYSDATETIME(), SYSDATETIME()
                            );
                            SET @affectedRows += @@ROWCOUNT;
                        END;
                    END;
                END;
                ELSE
                BEGIN
                    THROW 51136, 'Invalid text value format.', 1;
                END;
            END

            /* -------------------------- INTEGER -------------------------- */
            ELSE IF @valueFieldType = 'INTEGER'
            BEGIN
                IF @fieldValueJsonType = 0
                BEGIN
                    UPDATE number_values
                    SET active = 0,
                        created_by = @userId,
                        changed_at = SYSDATETIME()
                    WHERE form_value_id = @valueFormValueId
                      AND field_id = @valueFieldId
                      AND active = 1
                      AND EXISTS (
                          SELECT 1 FROM form_values AS fv
                          WHERE fv.id = @valueFormValueId AND fv.active = 1
                      );
                    SET @affectedRows += @@ROWCOUNT;
                END
                ELSE IF @fieldValueJsonType = 2
                BEGIN
                    SET @integerValue = TRY_CONVERT(BIGINT, @rawFieldValue);
                    IF @integerValue IS NULL
                    BEGIN
                        THROW 51121, 'Invalid integer number value format.', 1;
                    END;

                    IF @uniqueEnabled = 1 AND EXISTS (
                        SELECT 1
                        FROM number_values AS nv
                        INNER JOIN form_values AS fv
                            ON fv.id = nv.form_value_id
                           AND fv.active = 1
                        INNER JOIN form_fields AS ff
                            ON ff.form_id = fv.form_id
                           AND ff.field_id = @valueFieldId
                           AND ff.active = 1
                        WHERE fv.form_id = @valueFormId
                          AND CONVERT(BIGINT, nv.[value]) = @integerValue
                          AND nv.active = 1
                          AND nv.form_value_id <> @valueFormValueId
                    )
                    BEGIN
                        THROW 51122, 'duplicate integer value', 1;
                    END;

                    IF NOT EXISTS (
                        SELECT 1 FROM number_values
                        WHERE form_value_id = @valueFormValueId
                          AND field_id = @valueFieldId
                          AND active = 1
                    )
                    BEGIN
                        INSERT INTO number_values (
                            form_value_id, field_id, [value], created_by, active
                        )
                        VALUES (
                            @valueFormValueId, @valueFieldId,
                            CONVERT(FLOAT, @integerValue), @userId, 1
                        );
                        SET @affectedRows += @@ROWCOUNT;
                    END
                    ELSE
                    BEGIN
                        DECLARE @existingIntegerValue FLOAT;
                        SELECT TOP (1) @existingIntegerValue = nv.[value]
                        FROM number_values AS nv
                        WHERE nv.form_value_id = @valueFormValueId
                          AND nv.field_id = @valueFieldId
                          AND nv.active = 1;

                        IF @existingIntegerValue <> CONVERT(FLOAT, @integerValue)
                        BEGIN
                            UPDATE number_values
                            SET active = 0,
                                created_by = @userId,
                                changed_at = SYSDATETIME()
                            WHERE form_value_id = @valueFormValueId
                              AND field_id = @valueFieldId
                              AND active = 1;
                            SET @affectedRows += @@ROWCOUNT;

                            INSERT INTO number_values (
                                id, form_value_id, field_id, [value], created_by,
                                active, created_at, changed_at
                            )
                            VALUES (
                                NEWID(), @valueFormValueId, @valueFieldId,
                                CONVERT(FLOAT, @integerValue), @userId, 1,
                                SYSDATETIME(), SYSDATETIME()
                            );
                            SET @affectedRows += @@ROWCOUNT;
                        END;
                    END;
                END
                ELSE
                BEGIN
                    THROW 51121, 'Invalid integer number value format.', 1;
                END;
            END

            /* ---------------------------- FLOAT --------------------------- */
            ELSE IF @valueFieldType = 'FLOAT'
            BEGIN
                IF @fieldValueJsonType = 0
                BEGIN
                    UPDATE number_values
                    SET active = 0,
                        created_by = @userId,
                        changed_at = SYSDATETIME()
                    WHERE form_value_id = @valueFormValueId
                      AND field_id = @valueFieldId
                      AND active = 1
                      AND EXISTS (
                          SELECT 1 FROM form_values AS fv
                          WHERE fv.id = @valueFormValueId AND fv.active = 1
                      );
                    SET @affectedRows += @@ROWCOUNT;
                END
                ELSE IF @fieldValueJsonType = 2
                BEGIN
                    SET @numberValue = TRY_CONVERT(FLOAT, @rawFieldValue);
                    IF @numberValue IS NULL
                    BEGIN
                        THROW 51123, 'Invalid float number value format.', 1;
                    END;

                    IF @uniqueEnabled = 1 AND EXISTS (
                        SELECT 1
                        FROM number_values AS nv
                        INNER JOIN form_values AS fv
                            ON fv.id = nv.form_value_id
                           AND fv.active = 1
                        INNER JOIN form_fields AS ff
                            ON ff.form_id = fv.form_id
                           AND ff.field_id = @valueFieldId
                           AND ff.active = 1
                        WHERE fv.form_id = @valueFormId
                          AND nv.[value] = @numberValue
                          AND nv.active = 1
                          AND nv.form_value_id <> @valueFormValueId
                    )
                    BEGIN
                        THROW 51124, 'duplicate floating value', 1;
                    END;

                    IF NOT EXISTS (
                        SELECT 1 FROM number_values
                        WHERE form_value_id = @valueFormValueId
                          AND field_id = @valueFieldId
                          AND active = 1
                    )
                    BEGIN
                        INSERT INTO number_values (
                            form_value_id, field_id, [value], created_by, active
                        )
                        VALUES (
                            @valueFormValueId, @valueFieldId,
                            @numberValue, @userId, 1
                        );
                        SET @affectedRows += @@ROWCOUNT;
                    END
                    ELSE
                    BEGIN
                        DECLARE @existingFloatValue FLOAT;
                        SELECT TOP (1) @existingFloatValue = nv.[value]
                        FROM number_values AS nv
                        WHERE nv.form_value_id = @valueFormValueId
                          AND nv.field_id = @valueFieldId
                          AND nv.active = 1;

                        IF @existingFloatValue <> @numberValue
                        BEGIN
                            UPDATE number_values
                            SET active = 0,
                                created_by = @userId,
                                changed_at = SYSDATETIME()
                            WHERE form_value_id = @valueFormValueId
                              AND field_id = @valueFieldId
                              AND active = 1;
                            SET @affectedRows += @@ROWCOUNT;

                            INSERT INTO number_values (
                                id, form_value_id, field_id, [value], created_by,
                                active, created_at, changed_at
                            )
                            VALUES (
                                NEWID(), @valueFormValueId, @valueFieldId,
                                @numberValue, @userId, 1,
                                SYSDATETIME(), SYSDATETIME()
                            );
                            SET @affectedRows += @@ROWCOUNT;
                        END;
                    END;
                END
                ELSE
                BEGIN
                    THROW 51123, 'Invalid float number value format.', 1;
                END;
            END

            /* ---------------------------- BOOL --------------------------- */
            ELSE IF @valueFieldType = 'BOOL'
            BEGIN
                IF @fieldValueJsonType = 0
                BEGIN
                    UPDATE boolean_values
                    SET active = 0,
                        created_by = @userId,   
                        changed_at = SYSDATETIME()
                    WHERE form_value_id = @valueFormValueId
                      AND field_id = @valueFieldId
                      AND active = 1
                      AND EXISTS (
                          SELECT 1 FROM form_values AS fv
                          WHERE fv.id = @valueFormValueId AND fv.active = 1
                      );
                    SET @affectedRows += @@ROWCOUNT;
                END
                ELSE IF @fieldValueJsonType = 3
                BEGIN
                    SET @booleanValue = CASE
                        WHEN LOWER(@rawFieldValue) = 'true' THEN 1
                        WHEN LOWER(@rawFieldValue) = 'false' THEN 0
                        ELSE NULL
                    END;

                    IF @booleanValue IS NOT NULL
                    BEGIN
                        IF @uniqueEnabled = 1 AND EXISTS (
                            SELECT 1
                            FROM boolean_values AS bv
                            INNER JOIN form_values AS fv
                                ON fv.id = bv.form_value_id
                               AND fv.active = 1
                            INNER JOIN form_fields AS ff
                                ON ff.form_id = fv.form_id
                               AND ff.field_id = @valueFieldId
                               AND ff.active = 1
                            WHERE fv.form_id = @valueFormId
                              AND bv.[value] = @booleanValue
                              AND bv.active = 1
                              AND bv.form_value_id <> @valueFormValueId
                        )
                        BEGIN
                            THROW 51125, 'duplicate boolean value', 1;
                        END;

                        IF NOT EXISTS (
                            SELECT 1 FROM boolean_values
                            WHERE form_value_id = @valueFormValueId
                              AND field_id = @valueFieldId
                              AND active = 1
                        )
                        BEGIN
                            INSERT INTO boolean_values (
                                form_value_id, field_id, [value], created_by, active
                            )
                            VALUES (
                                @valueFormValueId, @valueFieldId,
                                @booleanValue, @userId, 1
                            );
                            SET @affectedRows += @@ROWCOUNT;
                        END
                        ELSE
                        BEGIN
                            DECLARE @existingBooleanValue BIT;
                            SELECT TOP (1) @existingBooleanValue = bv.[value]
                            FROM boolean_values AS bv
                            WHERE bv.form_value_id = @valueFormValueId
                              AND bv.field_id = @valueFieldId
                              AND bv.active = 1;

                            IF @existingBooleanValue <> @booleanValue
                            BEGIN
                                UPDATE boolean_values
                                SET active = 0,
                                    created_by = @userId,
                                    changed_at = SYSDATETIME()
                                WHERE form_value_id = @valueFormValueId
                                  AND field_id = @valueFieldId
                                  AND active = 1;
                                SET @affectedRows += @@ROWCOUNT;

                                INSERT INTO boolean_values (
                                    id, form_value_id, field_id, [value], created_by,
                                    active, created_at, changed_at
                                )
                                VALUES (
                                    NEWID(), @valueFormValueId, @valueFieldId,
                                    @booleanValue, @userId, 1,
                                    SYSDATETIME(), SYSDATETIME()
                                );
                                SET @affectedRows += @@ROWCOUNT;
                            END;
                        END;
                    END;
                END;
            END

            /* ----------------------------- DATE --------------------------- */
            ELSE IF @valueFieldType = 'DATE'
            BEGIN
                IF @fieldValueJsonType = 0
                BEGIN
                    UPDATE datetime_values
                    SET active = 0,
                        created_by = @userId,
                        changed_at = SYSDATETIME()
                    WHERE form_value_id = @valueFormValueId
                      AND field_id = @valueFieldId
                      AND active = 1
                      AND EXISTS (
                          SELECT 1 FROM form_values AS fv
                          WHERE fv.id = @valueFormValueId AND fv.active = 1
                      );
                    SET @affectedRows += @@ROWCOUNT;
                END
                ELSE IF @fieldValueJsonType = 1
                BEGIN
                    DECLARE @dateOnly DATE;
                    IF DATALENGTH(@rawFieldValue) <> 20
                       OR @rawFieldValue NOT LIKE '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'
                    BEGIN
                        THROW 51126, 'invalid date format', 1;
                    END;

                    SET @dateOnly = TRY_CONVERT(DATE, @rawFieldValue, 23);
                    IF @dateOnly IS NULL
                    BEGIN
                        THROW 51126, 'invalid date format', 1;
                    END;

                    SET @dateValue = CAST(@dateOnly AS DATETIME);

                    IF @uniqueEnabled = 1 AND EXISTS (
                        SELECT 1
                        FROM datetime_values AS dv
                        INNER JOIN form_values AS fv
                            ON fv.id = dv.form_value_id
                           AND fv.active = 1
                        INNER JOIN form_fields AS ff
                            ON ff.form_id = fv.form_id
                           AND ff.field_id = @valueFieldId
                           AND ff.active = 1
                        WHERE fv.form_id = @valueFormId
                          AND CONVERT(NVARCHAR(10), dv.[start], 121) = @rawFieldValue
                          AND dv.active = 1
                          AND dv.form_value_id <> @valueFormValueId
                    )
                    BEGIN
                        THROW 51127, 'duplicate date value', 1;
                    END;

                    IF NOT EXISTS (
                        SELECT 1 FROM datetime_values
                        WHERE form_value_id = @valueFormValueId
                          AND field_id = @valueFieldId
                          AND active = 1
                    )
                    BEGIN
                        INSERT INTO datetime_values (
                            form_value_id, field_id, [start], created_by, active
                        )
                        VALUES (
                            @valueFormValueId, @valueFieldId,
                            @dateValue, @userId, 1
                        );
                        SET @affectedRows += @@ROWCOUNT;
                    END
                    ELSE
                    BEGIN
                        DECLARE @existingDateValue DATETIME;
                        SELECT TOP (1) @existingDateValue = dv.[start]
                        FROM datetime_values AS dv
                        WHERE dv.form_value_id = @valueFormValueId
                          AND dv.field_id = @valueFieldId
                          AND dv.active = 1;

                        IF @existingDateValue <> @dateValue
                        BEGIN
                            UPDATE datetime_values
                            SET active = 0,
                                created_by = @userId,
                                changed_at = SYSDATETIME()
                            WHERE form_value_id = @valueFormValueId
                              AND field_id = @valueFieldId
                              AND active = 1;
                            SET @affectedRows += @@ROWCOUNT;

                            INSERT INTO datetime_values (
                                id, form_value_id, field_id, [start], created_by,
                                active, created_at, changed_at
                            )
                            VALUES (
                                NEWID(), @valueFormValueId, @valueFieldId,
                                @dateValue, @userId, 1,
                                SYSDATETIME(), SYSDATETIME()
                            );
                            SET @affectedRows += @@ROWCOUNT;
                        END;
                    END;
                END
                ELSE
                BEGIN
                    THROW 51126, 'Invalid date value format.', 1;
                END;
            END

            /* --------------------------- DATETIME ------------------------- */
            ELSE IF @valueFieldType = 'DATETIME'
            BEGIN
                IF @fieldValueJsonType = 0
                BEGIN
                    UPDATE datetime_values
                    SET active = 0,
                        created_by = @userId,
                        changed_at = SYSDATETIME()
                    WHERE form_value_id = @valueFormValueId
                      AND field_id = @valueFieldId
                      AND active = 1
                      AND EXISTS (
                          SELECT 1 FROM form_values AS fv
                          WHERE fv.id = @valueFormValueId AND fv.active = 1
                      );
                    SET @affectedRows += @@ROWCOUNT;
                END
                ELSE IF @fieldValueJsonType = 1
                BEGIN
                    SET @parsedDatetimeValue = TRY_CONVERT(
                        DATETIME2(7),
                        REPLACE(@rawFieldValue, 'T', ' '),
                        121
                    );
                    IF @parsedDatetimeValue IS NULL OR LEN(@rawFieldValue) <> 16
                    BEGIN
                        THROW 51128, 'invalid datetime format', 1;
                    END;
                    SET @dateValue = CAST(@parsedDatetimeValue AS DATETIME);

                    IF @uniqueEnabled = 1 AND EXISTS (
                        SELECT 1
                        FROM datetime_values AS dv
                        INNER JOIN form_values AS fv
                            ON fv.id = dv.form_value_id
                           AND fv.active = 1
                        INNER JOIN form_fields AS ff
                            ON ff.form_id = fv.form_id
                           AND ff.field_id = @valueFieldId
                           AND ff.active = 1
                        WHERE fv.form_id = @valueFormId
                          AND CONVERT(NVARCHAR(10), dv.[start], 121) = LEFT(@rawFieldValue, 10)
                          AND dv.active = 1
                          AND dv.form_value_id <> @valueFormValueId
                    )
                    BEGIN
                        THROW 51129, 'duplicate timestamp value', 1;
                    END;

                    IF NOT EXISTS (
                        SELECT 1 FROM datetime_values
                        WHERE form_value_id = @valueFormValueId
                          AND field_id = @valueFieldId
                          AND active = 1
                    )
                    BEGIN
                        INSERT INTO datetime_values (
                            form_value_id, field_id, [start], created_by, active
                        )
                        VALUES (
                            @valueFormValueId, @valueFieldId,
                            @dateValue, @userId, 1
                        );
                        SET @affectedRows += @@ROWCOUNT;
                    END
                    ELSE
                    BEGIN
                        DECLARE @existingDatetimeValue DATETIME;
                        SELECT TOP (1) @existingDatetimeValue = dv.[start]
                        FROM datetime_values AS dv
                        WHERE dv.form_value_id = @valueFormValueId
                          AND dv.field_id = @valueFieldId
                          AND dv.active = 1;

                        IF @existingDatetimeValue <> @dateValue
                        BEGIN
                            UPDATE datetime_values
                            SET active = 0,
                                created_by = @userId,
                                changed_at = SYSDATETIME()
                            WHERE form_value_id = @valueFormValueId
                              AND field_id = @valueFieldId
                              AND active = 1;
                            SET @affectedRows += @@ROWCOUNT;

                            INSERT INTO datetime_values (
                                id, form_value_id, field_id, [start], created_by,
                                active, created_at, changed_at
                            )
                            VALUES (
                                NEWID(), @valueFormValueId, @valueFieldId,
                                @dateValue, @userId, 1,
                                SYSDATETIME(), SYSDATETIME()
                            );
                            SET @affectedRows += @@ROWCOUNT;
                        END;
                    END;
                END
                ELSE
                BEGIN
                    THROW 51128, 'Invalid datetime value format.', 1;
                END;
            END

            /* ----------------------------- ENUM --------------------------- */
            ELSE IF @valueFieldType = 'ENUM'
            BEGIN
                IF @fieldValueJsonType = 0
                BEGIN
                    UPDATE enum_values
                    SET active = 0,
                        created_by = @userId,
                        changed_at = SYSDATETIME()
                    WHERE form_value_id = @valueFormValueId
                      AND enum_id IN (
                          SELECT eo.id
                          FROM enum_options AS eo
                          WHERE eo.field_id = @valueFieldId
                            AND eo.active = 1
                      )
                      AND active = 1
                      AND EXISTS (
                          SELECT 1 FROM form_values AS fv
                          WHERE fv.id = @valueFormValueId AND fv.active = 1
                      );
                    SET @affectedRows += @@ROWCOUNT;
                END
                ELSE IF @fieldValueJsonType = 1
                BEGIN
                    SET @enumValueId = TRY_CONVERT(UNIQUEIDENTIFIER, @rawFieldValue);

                    IF @enumValueId IS NULL
                    BEGIN
                        THROW 51131, 'Invalid enum value UUID.', 1;
                    END;

                    IF EXISTS (
                           SELECT 1
                           FROM enum_options AS eo
                           WHERE eo.id = @enumValueId
                             AND eo.field_id = @valueFieldId
                             AND eo.active = 1
                       )
                    BEGIN
                        IF @uniqueEnabled = 1 AND EXISTS (
                            SELECT 1
                            FROM enum_values AS ev
                            INNER JOIN form_values AS fv
                                ON fv.id = ev.form_value_id
                               AND fv.active = 1
                            INNER JOIN form_fields AS ff
                                ON ff.form_id = fv.form_id
                               AND ff.field_id = @valueFieldId
                               AND ff.active = 1
                            WHERE fv.form_id = @valueFormId
                              AND ev.enum_id = @enumValueId
                              AND ev.active = 1
                              AND ev.form_value_id <> @valueFormValueId
                        )
                        BEGIN
                            THROW 51130, 'duplicate enum id value', 1;
                        END;

                        DECLARE @savedEnumId UNIQUEIDENTIFIER;
                        SELECT TOP (1)
                            @savedEnumId = ev.enum_id
                        FROM enum_values AS ev
                        INNER JOIN enum_options AS eo
                            ON eo.id = ev.enum_id
                           AND eo.field_id = @valueFieldId
                           AND eo.active = 1
                        WHERE ev.form_value_id = @valueFormValueId
                          AND ev.active = 1;

                        IF @savedEnumId IS NULL
                        BEGIN
                            INSERT INTO enum_values (
                                form_value_id, enum_id, created_by, active
                            )
                            VALUES (
                                @valueFormValueId, @enumValueId, @userId, 1
                            );
                            SET @affectedRows += @@ROWCOUNT;
                        END
                        ELSE IF @savedEnumId <> @enumValueId
                        BEGIN
                            UPDATE enum_values
                            SET active = 0,
                                created_by = @userId,
                                changed_at = SYSDATETIME()
                            WHERE form_value_id = @valueFormValueId
                              AND enum_id = @savedEnumId
                              AND active = 1;
                            SET @affectedRows += @@ROWCOUNT;

                            INSERT INTO enum_values (
                                id, form_value_id, enum_id, created_by,
                                active, created_at, changed_at
                            )
                            VALUES (
                                NEWID(), @valueFormValueId, @enumValueId,
                                @userId, 1, SYSDATETIME(), SYSDATETIME()
                            );
                            SET @affectedRows += @@ROWCOUNT;
                        END;
                    END;
                END;
            END;
        END;

        FETCH NEXT FROM value_cursor INTO
            @valueFormId,
            @valueFormValueId,
            @valueFieldId,
            @valueFieldType,
            @valueFieldJson;
    END;

    CLOSE value_cursor;
    DEALLOCATE value_cursor;

END TRY
BEGIN CATCH
    IF CURSOR_STATUS('local', 'identifier_cursor') >= 0
    BEGIN
        CLOSE identifier_cursor;
        DEALLOCATE identifier_cursor;
    END;
    IF CURSOR_STATUS('local', 'field_cursor') >= 0
    BEGIN
        CLOSE field_cursor;
        DEALLOCATE field_cursor;
    END;
    THROW;
END CATCH;
