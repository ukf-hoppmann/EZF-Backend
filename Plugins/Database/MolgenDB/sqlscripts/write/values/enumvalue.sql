DECLARE @savedEnumId UNIQUEIDENTIFIER
SET @savedEnumId =
    (SELECT TOP 1 enumvalues.enum_id
    FROM enum_values AS enumvalues
        INNER JOIN enum_options enumoptions ON 
            enumoptions.id = enumvalues.enum_id
            AND enumoptions.active = 1
        WHERE
            enumvalues.form_value_id = @p1
            AND enumoptions.field_id = @p2
            AND enumvalues.active = 1)

DECLARE @changedEnumId UNIQUEIDENTIFIER
SET @changedEnumId = 
    (SELECT TOP 1 enumoptions.id
    FROM enum_options AS enumoptions
        WHERE
            enumoptions.field_id = @p2
            AND enumoptions.id = @p3
            AND enumoptions.active = 1)

IF (@savedEnumId IS NULL AND @changedEnumId IS NOT NULL)
    INSERT INTO enum_values (form_value_id, enum_id, created_by, active)
        VALUES (@p1, @changedEnumId, @p4, 1)
ELSE
BEGIN
    IF (@savedEnumId != @changedEnumId)
    BEGIN
        UPDATE enum_values SET active = 0, changed_at = SYSDATETIME()
            WHERE
                form_value_id = @p1
                AND enum_id = @savedEnumId
                AND active = 1

        INSERT INTO enum_values (id, form_value_id, enum_id, created_by, active, created_at, changed_at)
            VALUES (NEWID(), @p1, @changedEnumId, @p4, 1, SYSDATETIME(), SYSDATETIME())
    END
END