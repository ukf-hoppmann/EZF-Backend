SET XACT_ABORT ON;

BEGIN TRY
    DECLARE @username NVARCHAR(256) = @p1;
    DECLARE @isNew BIT = @p2;
    DECLARE @requestedProcessValueId UNIQUEIDENTIFIER = @p3;
    DECLARE @patientId UNIQUEIDENTIFIER = @p4;
    DECLARE @processId UNIQUEIDENTIFIER = @p5;
    DECLARE @formJson NVARCHAR(MAX) = @p6;

    /* ---------------------------------------------------------------------
       1. Legacy load_user_id(): users.username LIKE @p1 + '%'
       --------------------------------------------------------------------- */
    DECLARE @userId UNIQUEIDENTIFIER;

    SELECT TOP (1)
        @userId = u.id
    FROM users AS u
    WHERE u.username LIKE (@username + '%')
    ORDER BY u.id;

    IF @userId IS NULL
    BEGIN
        THROW 51001, 'Authenticated user was not found.', 1;
    END;

    /* ---------------------------------------------------------------------
       2. Form identity / position
       --------------------------------------------------------------------- */
    DECLARE @formId UNIQUEIDENTIFIER = TRY_CONVERT(
        UNIQUEIDENTIFIER,
        JSON_VALUE(@formJson, '$.form_id')
    );

    IF @formId IS NULL
    BEGIN
        THROW 51002, 'Process form does not contain a valid form_id.', 1;
    END;

    DECLARE @formPosition INT = TRY_CONVERT(
        INT,
        JSON_VALUE(@formJson, '$.form_position')
    );

    IF @formPosition IS NULL
    BEGIN
        THROW 51003, 'Process form does not contain a valid form_position.', 1;
    END;

    DECLARE @rawFormCreatedAt NVARCHAR(100) =
        NULLIF(LTRIM(RTRIM(JSON_VALUE(@formJson, '$.created_at'))), '');

    DECLARE @normalizedFormCreatedAt NVARCHAR(100) =
        CASE
            WHEN @rawFormCreatedAt IS NULL THEN NULL
            ELSE REPLACE(@rawFormCreatedAt, 'T', ' ')
        END;

     DECLARE @initialFormCreatedAt DATETIME =
        CASE
            WHEN @normalizedFormCreatedAt IS NULL THEN NULL
            ELSE TRY_CONVERT(
                DATETIME,
                LEFT(@normalizedFormCreatedAt, 23),
                121
            )
        END;

    IF @rawFormCreatedAt IS NOT NULL
       AND @initialFormCreatedAt IS NULL
    BEGIN
        THROW 51004, 'Form created_at is not a valid database timestamp.', 1;
    END;

    /* ---------------------------------------------------------------------
       3. Process value

       Mirrors fetch_form_value_data():
         a) find active process value for patient/process
         b) only the requested process_value_id is accepted as existing
         c) if new / not found -> insert using the requested PK
         d) otherwise update current_step in place
       --------------------------------------------------------------------- */
    DECLARE @processValueId UNIQUEIDENTIFIER = @requestedProcessValueId;
    DECLARE @foundProcessValueId UNIQUEIDENTIFIER;
    DECLARE @foundProcessValueCreatedAt DATETIME;

    SELECT TOP (1)
        @foundProcessValueId = pv.id,
        @foundProcessValueCreatedAt = pv.created_at
    FROM process_values AS pv
    WHERE
        pv.patient_id = @patientId
        AND pv.process_id = @processId
        AND pv.active = 1
        AND pv.id = @requestedProcessValueId;

    DECLARE @effectiveProcessIsNew BIT = CASE
        WHEN @isNew = 1 OR @foundProcessValueId IS NULL THEN 1
        ELSE 0
    END;

    IF @effectiveProcessIsNew = 1
    BEGIN
        IF NOT EXISTS (
            SELECT 1
            FROM process_values AS pv
            WHERE
                pv.id = @processValueId
                AND pv.patient_id = @patientId
                AND pv.process_id = @processId
                AND pv.active = 1
        )
        BEGIN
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
                SYSUTCDATETIME()
            );
        END
        ELSE
        BEGIN
            DECLARE @existingCurrentStep INT;

            SELECT TOP (1)
                @existingCurrentStep = pv.current_step
            FROM process_values AS pv
            WHERE
                pv.id = @processValueId
                AND pv.patient_id = @patientId
                AND pv.process_id = @processId
                AND pv.active = 1;

            IF @existingCurrentStep <> 1
            BEGIN
                UPDATE process_values
                SET
                    active = 0,
                    created_by = @userId,
                    changed_at = SYSDATETIME()
                WHERE
                    id = @processValueId
                    AND patient_id = @patientId
                    AND process_id = @processId
                    AND active = 1;

                INSERT INTO process_values (
                    id,
                    patient_id,
                    process_id,
                    current_step,
                    active,
                    created_by,
                    created_at,
                    changed_at
                )
                VALUES (
                    NEWID(),
                    @patientId,
                    @processId,
                    1,
                    1,
                    @userId,
                    SYSUTCDATETIME(),
                    SYSDATETIME()
                );
            END;
        END;

        SELECT TOP (1)
            @processValueId = pv.id
        FROM process_values AS pv
        WHERE
            pv.patient_id = @patientId
            AND pv.process_id = @processId
            AND pv.active = 1
            AND pv.id = @requestedProcessValueId;

        IF @processValueId IS NULL
        BEGIN
            THROW 51005, 'Process value could not be resolved after persistence.', 1;
        END;
    END
    ELSE
    BEGIN
        DECLARE @currentStep INT = @formPosition + 1;

        UPDATE process_values
        SET
            current_step = @currentStep,
            created_by = @userId,
            changed_at = SYSDATETIME()
        WHERE
            id = @processValueId
            AND patient_id = @patientId
            AND process_id = @processId;
    END;

    /* ---------------------------------------------------------------------
       4. Resolve / create the central form_value ID

       IMPORTANT: PersistProcessForm does NOT version form_values when an
       active root form_value already exists. The existing form_value.id is
       reused and becomes the FK root for all concrete field values.
       --------------------------------------------------------------------- */
    DECLARE @formValueId UNIQUEIDENTIFIER;
    DECLARE @serializedFormValueId UNIQUEIDENTIFIER = TRY_CONVERT(
        UNIQUEIDENTIFIER,
        JSON_VALUE(@formJson, '$.form_value_id')
    );
    DECLARE @parentFormValueId UNIQUEIDENTIFIER = TRY_CONVERT(
        UNIQUEIDENTIFIER,
        JSON_VALUE(@formJson, '$.parent_form_value_id')
    );

    IF @parentFormValueId IS NOT NULL
    BEGIN
        SET @formValueId = @parentFormValueId;
    END
    ELSE IF @serializedFormValueId IS NOT NULL
    BEGIN
        SET @formValueId = @serializedFormValueId;
    END
    ELSE
    BEGIN
        SELECT TOP (1)
            @formValueId = fv.id
        FROM form_values AS fv
        WHERE
            fv.patient_id = @patientId
            AND fv.process_value_id = @processValueId
            AND fv.form_id = @formId
            AND fv.active = 1
            AND (
                NOT EXISTS (
                    SELECT 1
                    FROM form_form_values AS ffv
                    WHERE
                        ffv.form_value_id = fv.id
                        OR ffv.child_form_value_id = fv.id
                )
                OR
                (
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
    END;

    IF @formValueId IS NOT NULL
       AND NOT EXISTS (
            SELECT 1
            FROM form_values AS fv
            WHERE
                fv.id = @formValueId
                AND fv.patient_id = @patientId
                AND fv.process_value_id = @processValueId
                AND fv.form_id = @formId
                AND fv.active = 1
       )
    BEGIN
        THROW 51006, 'Provided form_value_id does not belong to the active process form.', 1;
    END;

    IF @formValueId IS NULL
    BEGIN
        DECLARE @InsertedFormValue TABLE (
            id UNIQUEIDENTIFIER NOT NULL
        );

        INSERT INTO form_values (
            process_value_id,
            form_id,
            patient_id,
            active,
            created_by,
            created_at
        )
        OUTPUT INSERTED.id INTO @InsertedFormValue(id)
        VALUES (
            @processValueId,
            @formId,
            @patientId,
            1,
            @userId,
            COALESCE(@initialFormCreatedAt, CONVERT(DATETIME, SYSUTCDATETIME()))
        );

        SELECT TOP (1)
            @formValueId = id
        FROM @InsertedFormValue;
    END;

    IF @formValueId IS NULL
    BEGIN
        THROW 51006, 'Form value could not be resolved.', 1;
    END;

    /* ---------------------------------------------------------------------
       5. Persist field values using the central form_values.id
       --------------------------------------------------------------------- */
    DECLARE @fieldJson NVARCHAR(MAX);
    DECLARE @fieldId UNIQUEIDENTIFIER;
    DECLARE @fieldType NVARCHAR(32);
    DECLARE @fieldValue NVARCHAR(MAX);
    DECLARE @fieldValueType INT;
    DECLARE @hasUniqueFieldValue BIT;

    DECLARE @existingTextValue VARCHAR(MAX);
    DECLARE @existingNumberValue FLOAT;
    DECLARE @existingBooleanValue BIT;
    DECLARE @existingDatetimeValue DATETIME;
    DECLARE @existingEnumId UNIQUEIDENTIFIER;
    DECLARE @changedEnumId UNIQUEIDENTIFIER;
    DECLARE @dateValue DATETIME;
    DECLARE @numberValue FLOAT;
    DECLARE @integerValue BIGINT;
    DECLARE @booleanValue BIT;

    DECLARE field_cursor CURSOR LOCAL FAST_FORWARD FOR
        SELECT value
        FROM OPENJSON(@formJson, '$.form_fields');

    OPEN field_cursor;
    FETCH NEXT FROM field_cursor INTO @fieldJson;

    WHILE @@FETCH_STATUS = 0
    BEGIN
        SET @fieldId = TRY_CONVERT(
            UNIQUEIDENTIFIER,
            JSON_VALUE(@fieldJson, '$.field_id')
        );
        SET @fieldType = UPPER(JSON_VALUE(@fieldJson, '$.field_type'));
        SET @fieldValue = NULL;
        SET @fieldValueType = 0;

        SELECT TOP (1)
            @fieldValueType = [type]
        FROM OPENJSON(@fieldJson)
        WHERE [key] = 'field_value';

        SELECT TOP (1)
            @fieldValue = field_value
        FROM OPENJSON(@fieldJson)
        WITH (
            field_value NVARCHAR(MAX) '$.field_value'
        );

        IF @fieldId IS NOT NULL
        BEGIN
            SET @existingTextValue = NULL;
            SET @existingNumberValue = NULL;
            SET @existingBooleanValue = NULL;
            SET @existingDatetimeValue = NULL;
            SET @existingEnumId = NULL;
            SET @changedEnumId = NULL;
            SET @dateValue = NULL;
            SET @numberValue = NULL;
            SET @integerValue = NULL;
            SET @booleanValue = NULL;

            SET @hasUniqueFieldValue = 0;

            IF EXISTS (
                SELECT 1
                FROM OPENJSON(@fieldJson, '$.field_options') AS option_row
                WHERE LOWER(JSON_VALUE(option_row.value, '$.option')) = 'uniquefieldvalue'
            )
            AND EXISTS (
                SELECT 1
                FROM field_options AS fo
                INNER JOIN field_field_options AS ffo
                    ON ffo.field_option_id = fo.id
                INNER JOIN form_field_options AS fffo
                    ON fffo.field_option_id = fo.id
                INNER JOIN form_fields AS ff
                    ON ff.id = fffo.form_field_id
                WHERE
                    ff.form_id = @formId
                    AND ffo.field_id = @fieldId
                    AND fo.option_name = 'uniquefieldvalue'
                    AND fo.active = 1
                    AND ffo.active = 1
                    AND fffo.active = 1
                    AND ff.active = 1
            )
            BEGIN
                SET @hasUniqueFieldValue = 1;
            END;

            IF @hasUniqueFieldValue = 1
               AND NOT (
                    @fieldType = 'STR'
                    AND LTRIM(RTRIM(COALESCE(@fieldValue, ''))) = ''
               )
               AND NOT (@fieldValueType = 0)
            BEGIN
                DECLARE @uniqueConflict BIT = 0;
                DECLARE @candidateEnumId UNIQUEIDENTIFIER;
                DECLARE @candidateNumber FLOAT;
                DECLARE @candidateBool BIT;

                IF @fieldType = 'ENUM'
                BEGIN
                    SET @candidateEnumId = TRY_CONVERT(UNIQUEIDENTIFIER, @fieldValue);

                    IF @candidateEnumId IS NOT NULL
                    AND EXISTS (
                        SELECT 1
                        FROM enum_values AS ev
                        INNER JOIN enum_options AS eo
                            ON eo.id = ev.enum_id
                        INNER JOIN form_values AS fv
                            ON fv.id = ev.form_value_id
                        INNER JOIN form_fields AS ff
                            ON ff.form_id = fv.form_id
                        WHERE
                            fv.form_id = @formId
                            AND ff.field_id = @fieldId
                            AND ev.enum_id = @candidateEnumId
                            AND ev.form_value_id <> @formValueId
                            AND fv.active = 1
                            AND ff.active = 1
                            AND eo.active = 1
                            AND ev.active = 1
                    )
                    BEGIN
                        SET @uniqueConflict = 1;
                    END;
                END
                ELSE IF @fieldType = 'STR'
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM text_values AS tv
                        INNER JOIN form_values AS fv
                            ON fv.id = tv.form_value_id
                        INNER JOIN form_fields AS ff
                            ON ff.form_id = fv.form_id
                        WHERE
                            fv.form_id = @formId
                            AND ff.field_id = @fieldId
                            AND tv.form_value_id <> @formValueId
                            AND tv.[value] = @fieldValue
                            AND fv.active = 1
                            AND ff.active = 1
                            AND tv.active = 1
                    )
                    BEGIN
                        SET @uniqueConflict = 1;
                    END;
                END
                ELSE IF @fieldType = 'INTEGER' OR @fieldType = 'FLOAT'
                BEGIN
                    SET @candidateNumber = TRY_CONVERT(FLOAT, @fieldValue);

                    IF @candidateNumber IS NOT NULL
                    AND EXISTS (
                        SELECT 1
                        FROM number_values AS nv
                        INNER JOIN form_values AS fv
                            ON fv.id = nv.form_value_id
                        INNER JOIN form_fields AS ff
                            ON ff.form_id = fv.form_id
                        WHERE
                            fv.form_id = @formId
                            AND ff.field_id = @fieldId
                            AND nv.form_value_id <> @formValueId
                            AND nv.[value] = @candidateNumber
                            AND fv.active = 1
                            AND ff.active = 1
                            AND nv.active = 1
                    )
                    BEGIN
                        SET @uniqueConflict = 1;
                    END;
                END
                ELSE IF @fieldType = 'DATE' OR @fieldType = 'DATETIME'
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM datetime_values AS dv
                        INNER JOIN form_values AS fv
                            ON fv.id = dv.form_value_id
                        INNER JOIN form_fields AS ff
                            ON ff.form_id = fv.form_id
                        WHERE
                            fv.form_id = @formId
                            AND ff.field_id = @fieldId
                            AND dv.form_value_id <> @formValueId
                            AND CONVERT(NVARCHAR(10), dv.[start], 121) = LEFT(@fieldValue, 10)
                            AND fv.active = 1
                            AND ff.active = 1
                            AND dv.active = 1
                    )
                    BEGIN
                        SET @uniqueConflict = 1;
                    END;
                END
                ELSE IF @fieldType = 'BOOL'
                BEGIN
                    SET @candidateBool = CASE
                        WHEN LOWER(@fieldValue) = 'true' THEN 1
                        WHEN LOWER(@fieldValue) = 'false' THEN 0
                        ELSE NULL
                    END;

                    IF @candidateBool IS NOT NULL
                    AND EXISTS (
                        SELECT 1
                        FROM boolean_values AS bv
                        INNER JOIN form_values AS fv
                            ON fv.id = bv.form_value_id
                        INNER JOIN form_fields AS ff
                            ON ff.form_id = fv.form_id
                        WHERE
                            fv.form_id = @formId
                            AND ff.field_id = @fieldId
                            AND bv.form_value_id <> @formValueId
                            AND bv.[value] = @candidateBool
                            AND fv.active = 1
                            AND ff.active = 1
                            AND bv.active = 1
                    )
                    BEGIN
                        SET @uniqueConflict = 1;
                    END;
                END;

                IF @uniqueConflict = 1
                BEGIN
                    THROW 51007, 'The submitted field value violates UNIQUE_FIELDVALUE.', 1;
                END;
            END;

            IF @fieldType = 'ENUM'
            BEGIN
                IF @fieldValueType = 1
                BEGIN
                    SET @changedEnumId = TRY_CONVERT(UNIQUEIDENTIFIER, @fieldValue);

                    SELECT TOP (1)
                        @changedEnumId = eo.id
                    FROM enum_options AS eo
                    WHERE
                        eo.field_id = @fieldId
                        AND eo.id = @changedEnumId
                        AND eo.active = 1;

                    SELECT TOP (1)
                        @existingEnumId = ev.enum_id
                    FROM enum_values AS ev
                    INNER JOIN enum_options AS eo
                        ON eo.id = ev.enum_id
                        AND eo.active = 1
                    WHERE
                        ev.form_value_id = @formValueId
                        AND eo.field_id = @fieldId
                        AND ev.active = 1;

                    IF @existingEnumId IS NULL AND @changedEnumId IS NOT NULL
                    BEGIN
                        INSERT INTO enum_values (
                            form_value_id,
                            enum_id,
                            created_by,
                            active
                        )
                        VALUES (
                            @formValueId,
                            @changedEnumId,
                            @userId,
                            1
                        );
                    END
                    ELSE IF @existingEnumId IS NOT NULL
                         AND @changedEnumId IS NOT NULL
                         AND @existingEnumId <> @changedEnumId
                    BEGIN
                        UPDATE enum_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND enum_id = @existingEnumId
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
                            @formValueId,
                            @changedEnumId,
                            @userId,
                            1,
                            SYSDATETIME(),
                            SYSDATETIME()
                        );
                    END;
                END
                ELSE IF @fieldValueType = 0
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM form_values
                        WHERE
                            id = @formValueId
                            AND active = 1
                    )
                    BEGIN
                        SELECT TOP (1)
                            @existingEnumId = ev.enum_id
                        FROM enum_values AS ev
                        INNER JOIN enum_options AS eo
                            ON eo.id = ev.enum_id
                            AND eo.active = 1
                        WHERE
                            ev.form_value_id = @formValueId
                            AND eo.field_id = @fieldId
                            AND ev.active = 1;

                        UPDATE enum_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND enum_id = @existingEnumId
                            AND active = 1;
                    END;
                END;
            END
            ELSE IF @fieldType = 'STR'
            BEGIN
                IF @fieldValueType = 0
                   OR LTRIM(RTRIM(COALESCE(@fieldValue, ''))) = ''
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM form_values
                        WHERE
                            id = @formValueId
                            AND active = 1
                    )
                    BEGIN
                        UPDATE text_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;
                    END;
                END
                ELSE IF @fieldValueType = 1
                BEGIN
                    SELECT TOP (1)
                        @existingTextValue = tv.[value]
                    FROM text_values AS tv
                    WHERE
                        tv.form_value_id = @formValueId
                        AND tv.field_id = @fieldId
                        AND tv.active = 1;

                    IF @existingTextValue IS NULL
                    BEGIN
                        INSERT INTO text_values (
                            form_value_id,
                            field_id,
                            [value],
                            created_by,
                            active
                        )
                        VALUES (
                            @formValueId,
                            @fieldId,
                            @fieldValue,
                            @userId,
                            1
                        );
                    END
                    ELSE IF @existingTextValue <> @fieldValue
                    BEGIN
                        UPDATE text_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;

                        INSERT INTO text_values (
                            id,
                            form_value_id,
                            field_id,
                            [value],
                            created_by,
                            active,
                            created_at,
                            changed_at
                        )
                        VALUES (
                            NEWID(),
                            @formValueId,
                            @fieldId,
                            @fieldValue,
                            @userId,
                            1,
                            SYSDATETIME(),
                            SYSDATETIME()
                        );
                    END;
                END
                ELSE
                BEGIN
                    THROW 51008, 'String field value has an invalid JSON type.', 1;
                END;
            END
            ELSE IF @fieldType = 'DATE'
            BEGIN
                IF @fieldValueType = 0
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM form_values
                        WHERE
                            id = @formValueId
                            AND active = 1
                    )
                    BEGIN
                        UPDATE datetime_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;
                    END;
                END
                ELSE IF @fieldValueType = 1
                BEGIN
                    IF LEN(@fieldValue) <> 10
                    BEGIN
                        THROW 51009, 'Date field value must use YYYY-MM-DD.', 1;
                    END;

                    SET @dateValue = TRY_CONVERT(DATE, @fieldValue, 23);

                    IF @dateValue IS NULL
                    BEGIN
                        THROW 51010, 'Date field value must use YYYY-MM-DD.', 1;
                    END;

                    SELECT TOP (1)
                        @existingDatetimeValue = dv.[start]
                    FROM datetime_values AS dv
                    WHERE
                        dv.form_value_id = @formValueId
                        AND dv.field_id = @fieldId
                        AND dv.active = 1;

                    IF @existingDatetimeValue IS NULL
                    BEGIN
                        INSERT INTO datetime_values (
                            form_value_id,
                            field_id,
                            [start],
                            created_by,
                            active
                        )
                        VALUES (
                            @formValueId,
                            @fieldId,
                            @dateValue,
                            @userId,
                            1
                        );
                    END
                    ELSE IF @existingDatetimeValue <> @dateValue
                    BEGIN
                        UPDATE datetime_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;

                        INSERT INTO datetime_values (
                            id,
                            form_value_id,
                            field_id,
                            [start],
                            created_by,
                            active,
                            created_at,
                            changed_at
                        )
                        VALUES (
                            NEWID(),
                            @formValueId,
                            @fieldId,
                            @dateValue,
                            @userId,
                            1,
                            SYSDATETIME(),
                            SYSDATETIME()
                        );
                    END;
                END
                ELSE
                BEGIN
                    THROW 51011, 'Date field value has an invalid JSON type.', 1;
                END;
            END
            ELSE IF @fieldType = 'DATETIME'
            BEGIN
                IF @fieldValueType = 0
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM form_values
                        WHERE
                            id = @formValueId
                            AND active = 1
                    )
                    BEGIN
                        UPDATE datetime_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;
                    END;
                END
                ELSE IF @fieldValueType = 1
                BEGIN
                    IF LEN(@fieldValue) <> 16
                    BEGIN
                        THROW 51012, 'Datetime field value must use YYYY-MM-DDTHH:MM.', 1;
                    END;

                    SET @dateValue = TRY_CONVERT(DATETIME, @fieldValue, 126);

                    IF @dateValue IS NULL
                    BEGIN
                        THROW 51013, 'Datetime field value must use YYYY-MM-DDTHH:MM.', 1;
                    END;

                    SELECT TOP (1)
                        @existingDatetimeValue = dv.[start]
                    FROM datetime_values AS dv
                    WHERE
                        dv.form_value_id = @formValueId
                        AND dv.field_id = @fieldId
                        AND dv.active = 1;

                    IF @existingDatetimeValue IS NULL
                    BEGIN
                        INSERT INTO datetime_values (
                            form_value_id,
                            field_id,
                            [start],
                            created_by,
                            active
                        )
                        VALUES (
                            @formValueId,
                            @fieldId,
                            @dateValue,
                            @userId,
                            1
                        );
                    END
                    ELSE IF @existingDatetimeValue <> @dateValue
                    BEGIN
                        UPDATE datetime_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;

                        INSERT INTO datetime_values (
                            id,
                            form_value_id,
                            field_id,
                            [start],
                            created_by,
                            active,
                            created_at,
                            changed_at
                        )
                        VALUES (
                            NEWID(),
                            @formValueId,
                            @fieldId,
                            @dateValue,
                            @userId,
                            1,
                            SYSDATETIME(),
                            SYSDATETIME()
                        );
                    END;
                END
                ELSE
                BEGIN
                    THROW 51014, 'Datetime field value has an invalid JSON type.', 1;
                END;
            END
            ELSE IF @fieldType = 'BOOL'
            BEGIN
                IF @fieldValueType = 0
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM form_values
                        WHERE
                            id = @formValueId
                            AND active = 1
                    )
                    BEGIN
                        UPDATE boolean_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;
                    END;
                END
                ELSE IF @fieldValueType = 3
                BEGIN
                    SET @booleanValue = CASE
                        WHEN LOWER(@fieldValue) = 'true' THEN 1
                        WHEN LOWER(@fieldValue) = 'false' THEN 0
                        ELSE NULL
                    END;

                    IF @booleanValue IS NOT NULL
                    BEGIN
                        SELECT TOP (1)
                            @existingBooleanValue = bv.[value]
                        FROM boolean_values AS bv
                        WHERE
                            bv.form_value_id = @formValueId
                            AND bv.field_id = @fieldId
                            AND bv.active = 1;

                        IF @existingBooleanValue IS NULL
                        BEGIN
                            INSERT INTO boolean_values (
                                form_value_id,
                                field_id,
                                [value],
                                created_by,
                                active
                            )
                            VALUES (
                                @formValueId,
                                @fieldId,
                                @booleanValue,
                                @userId,
                                1
                            );
                        END
                        ELSE IF @existingBooleanValue <> @booleanValue
                        BEGIN
                            UPDATE boolean_values
                            SET
                                active = 0,
                                created_by = @userId,
                                changed_at = SYSDATETIME()
                            WHERE
                                form_value_id = @formValueId
                                AND field_id = @fieldId
                                AND active = 1;

                            INSERT INTO boolean_values (
                                id,
                                form_value_id,
                                field_id,
                                [value],
                                created_by,
                                active,
                                created_at,
                                changed_at
                            )
                            VALUES (
                                NEWID(),
                                @formValueId,
                                @fieldId,
                                @booleanValue,
                                @userId,
                                1,
                                SYSDATETIME(),
                                SYSDATETIME()
                            );
                        END;
                    END;
                END;
            END
            ELSE IF @fieldType = 'INTEGER'
            BEGIN
                IF @fieldValueType = 0
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM form_values
                        WHERE
                            id = @formValueId
                            AND active = 1
                    )
                    BEGIN
                        UPDATE number_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;
                    END;
                END
                ELSE IF @fieldValueType = 2
                BEGIN
                    SET @integerValue = TRY_CONVERT(BIGINT, @fieldValue);

                    IF @integerValue IS NULL
                    BEGIN
                        THROW 51015, 'Integer field value has an invalid number format.', 1;
                    END;

                    SET @numberValue = CONVERT(FLOAT, @integerValue);

                    SELECT TOP (1)
                        @existingNumberValue = nv.[value]
                    FROM number_values AS nv
                    WHERE
                        nv.form_value_id = @formValueId
                        AND nv.field_id = @fieldId
                        AND nv.active = 1;

                    IF @existingNumberValue IS NULL
                    BEGIN
                        INSERT INTO number_values (
                            form_value_id,
                            field_id,
                            [value],
                            created_by,
                            active
                        )
                        VALUES (
                            @formValueId,
                            @fieldId,
                            @numberValue,
                            @userId,
                            1
                        );
                    END
                    ELSE IF @existingNumberValue <> @numberValue
                    BEGIN
                        UPDATE number_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;

                        INSERT INTO number_values (
                            id,
                            form_value_id,
                            field_id,
                            [value],
                            created_by,
                            active,
                            created_at,
                            changed_at
                        )
                        VALUES (
                            NEWID(),
                            @formValueId,
                            @fieldId,
                            @numberValue,
                            @userId,
                            1,
                            SYSDATETIME(),
                            SYSDATETIME()
                        );
                    END;
                END
                ELSE
                BEGIN
                    THROW 51016, 'Integer field value has an invalid JSON type.', 1;
                END;
            END
            ELSE IF @fieldType = 'FLOAT'
            BEGIN
                IF @fieldValueType = 0
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM form_values
                        WHERE
                            id = @formValueId
                            AND active = 1
                    )
                    BEGIN
                        UPDATE number_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;
                    END;
                END
                ELSE IF @fieldValueType = 2
                BEGIN
                    SET @numberValue = TRY_CONVERT(FLOAT, @fieldValue);

                    IF @numberValue IS NULL
                    BEGIN
                        THROW 51017, 'Float field value has an invalid number format.', 1;
                    END;

                    SELECT TOP (1)
                        @existingNumberValue = nv.[value]
                    FROM number_values AS nv
                    WHERE
                        nv.form_value_id = @formValueId
                        AND nv.field_id = @fieldId
                        AND nv.active = 1;

                    IF @existingNumberValue IS NULL
                    BEGIN
                        INSERT INTO number_values (
                            form_value_id,
                            field_id,
                            [value],
                            created_by,
                            active
                        )
                        VALUES (
                            @formValueId,
                            @fieldId,
                            @numberValue,
                            @userId,
                            1
                        );
                    END
                    ELSE IF @existingNumberValue <> @numberValue
                    BEGIN
                        UPDATE number_values
                        SET
                            active = 0,
                            created_by = @userId,
                            changed_at = SYSDATETIME()
                        WHERE
                            form_value_id = @formValueId
                            AND field_id = @fieldId
                            AND active = 1;

                        INSERT INTO number_values (
                            id,
                            form_value_id,
                            field_id,
                            [value],
                            created_by,
                            active,
                            created_at,
                            changed_at
                        )
                        VALUES (
                            NEWID(),
                            @formValueId,
                            @fieldId,
                            @numberValue,
                            @userId,
                            1,
                            SYSDATETIME(),
                            SYSDATETIME()
                        );
                    END;
                END
                ELSE
                BEGIN
                    THROW 51018, 'Float field value has an invalid JSON type.', 1;
                END;
            END;
        END;

        FETCH NEXT FROM field_cursor INTO @fieldJson;
    END;

    CLOSE field_cursor;
    DEALLOCATE field_cursor;
END TRY
BEGIN CATCH
    IF CURSOR_STATUS('local', 'field_cursor') >= 0
    BEGIN
        CLOSE field_cursor;
        DEALLOCATE field_cursor;
    END;

    THROW;
END CATCH;
