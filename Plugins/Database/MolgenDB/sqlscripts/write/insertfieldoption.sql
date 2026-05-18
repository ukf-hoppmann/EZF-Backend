DECLARE @optionId UNIQUEIDENTIFIER
SET @optionId = @p1

IF (NOT EXISTS (SELECT * FROM field_options
    WHERE
        id = @optionId
        AND field_id = @p2
    ))
    INSERT INTO field_options (id, field_id, option_name, active, created_by)
        VALUES (@optionId, @p2, @p3, 1, @p5)
ELSE
BEGIN
    UPDATE field_options SET active = 0, changed_at = SYSDATETIME()
    WHERE
        id = @optionId
        AND field_id = @p2

    UPDATE field_option_values SET active = 0, changed_at = SYSDATETIME()
    WHERE
        field_option_id = @optionId
        AND active = 1

    UPDATE form_field_options SET active = 0, changed_at = SYSDATETIME()
    WHERE
        field_option_id = @optionId
        AND active = 1

    SET @optionId = NEWID();
    INSERT INTO field_options (id, field_id, option_name, active, created_by)
        VALUES (@optionId, @p2, @p3, 1, @p5)
END

IF (NOT EXISTS (SELECT * FROM field_option_values
    WHERE
        field_option_id = @optionId
        AND active = 1
    ))
    INSERT INTO field_option_values (field_option_id, option_value, active, created_by)
        VALUES (@optionId, @p4, 1, @p5)
ELSE
BEGIN
    UPDATE field_option_values SET active = 0, changed_at = SYSDATETIME()
    WHERE
        field_option_id = @optionId
        AND active = 1

    INSERT INTO field_option_values (field_option_id, option_value, active, created_by)
        VALUES (@optionId, @p4, 1, @p5)
END

    -- DECLARE @existingValue VARCHAR(256)
    -- SET @existingValue =
    --     (SELECT TOP 1 fieldoptionvalues.option_value
    --     FROM field_option_values AS fieldoptionvalues
    --     WHERE
    --         field_option_id = @optionId
    --         AND active = 1)

    -- IF (@existingValue != @p4)
    -- BEGIN
    --     UPDATE field_option_values SET active = 0, changed_at = SYSDATETIME()
    --         WHERE
    --             field_option_id = @optionId
    --             AND active = 1
    
    --     IF (@p4 = '')
    --     BEGIN
    --         UPDATE field_options SET active = 0, changed_at = SYSDATETIME()
    --         WHERE
    --             id = @optionId
    --             AND active = 1 

    --         UPDATE form_field_options SET active = 0, changed_at = SYSDATETIME()
    --         WHERE
    --             field_option_id = @optionId
    --             AND active = 1
    --     END
    --     ELSE
    --     BEGIN
    --         UPDATE field_options SET active = 1, changed_at = SYSDATETIME()
    --         WHERE
    --             id = @optionId
    --             AND active = 0 

    --         UPDATE form_field_options SET active = 1, changed_at = SYSDATETIME()
    --         WHERE
    --             field_option_id = @optionId
    --             AND active = 0
    --      END
    -- END
    -- ELSE IF (@existingValue IS NOT NULL)
    -- BEGIN
    --     UPDATE field_options SET active = 1, changed_at = SYSDATETIME()
    --     WHERE
    --         id = @p1
    --         AND active = 0

    --     UPDATE form_field_options SET active = 1, changed_at = SYSDATETIME()
    --     WHERE
    --         field_option_id = @p1
    --         AND active = 0
    -- END
-- END   
