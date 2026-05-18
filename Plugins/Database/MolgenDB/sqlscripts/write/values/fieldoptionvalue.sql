IF (NOT EXISTS (SELECT * FROM field_option_values
        WHERE
            field_option_id = @p1
            AND active = 1
    ))
    INSERT INTO field_option_values (field_option_id, option_value, created_by, active)
        VALUES (@p1, @p2, @p3, 1)
ELSE
BEGIN
    DECLARE @existingValue VARCHAR(256)
    SET @existingValue =
        (SELECT TOP 1 fieldoptionvalues.option_value
        FROM field_option_values AS fieldoptionvalues
        WHERE
            field_option_id = @p1
            AND active = 1)

    IF (@existingValue != @p2)
    BEGIN
        UPDATE field_option_values SET active = 0, changed_at = SYSDATETIME()
            WHERE
                field_option_id = @p1
                AND active = 1
    
        IF (@p2 = '')
        BEGIN
            UPDATE field_options SET active = 0, changed_at = SYSDATETIME()
            WHERE
                id = @p1
                AND active = 1 

            -- UPDATE form_field_options SET active = 0, changed_at = SYSDATETIME()
            -- WHERE
            --     field_option_id = @p1
            --     AND active = 1
        END
        ELSE
        BEGIN
            UPDATE field_options SET active = 1, changed_at = SYSDATETIME()
            WHERE
                id = @p1
                AND active = 0 

            -- UPDATE form_field_options SET active = 1, changed_at = SYSDATETIME()
            -- WHERE
            --     field_option_id = @p1
            --     AND active = 0

            INSERT INTO field_option_values (id, field_option_id, option_value, created_by, active, created_at, changed_at)
                VALUES (NEWID(), @p1, @p2, @p3, 1, SYSDATETIME(), SYSDATETIME())
        END
    END    
END