IF (NOT EXISTS (SELECT * FROM field_options
    WHERE
        id = @p1
        AND field_id = @p2
    ))
    INSERT INTO field_options (id, field_id, option_name, active, created_by)
        VALUES (@p1, @p2, @p3, 1, @p6)
ELSE
BEGIN
    UPDATE field_options SET option_name = @p3, active = @p5, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND field_id = @p2
            AND (option_name != @p3 OR active != @p5)  
END

-- IF (NOT EXISTS (SELECT * FROM field_option_values
--         WHERE
--             field_option_id = @p1
--             AND active = 1
--     ))
--     INSERT INTO field_option_values (field_option_id, option_value, active, created_by)
--         VALUES (@p1, @p4, 1, @p6)
-- ELSE
-- BEGIN
--     DECLARE @existingValue VARCHAR(256)
--     SET @existingValue =
--         (SELECT TOP 1 fieldoptionvalues.option_value
--         FROM field_option_values AS fieldoptionvalues
--         WHERE
--             field_option_id = @p1
--             AND active = 1)

--     IF (@existingValue != @p4)
--     BEGIN
--         UPDATE field_option_values SET active = 0, changed_at = SYSDATETIME()
--             WHERE
--                 field_option_id = @p1
--                 AND active = 1

--         INSERT INTO field_option_values (id, field_option_id, option_value, active, created_by, created_at, changed_at)
--             VALUES (NEWID(), @p1, @p4, 1, @p6, SYSDATETIME(), SYSDATETIME())
--     END
-- END

IF (NOT EXISTS (SELECT * FROM field_option_values
    WHERE
        field_option_id = @p1
        AND active = 1
    ))
    INSERT INTO field_option_values (field_option_id, option_value, active, created_by)
        VALUES (@p1, @p4, 1, @p6)
ELSE
BEGIN
    UPDATE field_option_values SET active = 0, changed_at = SYSDATETIME()
        WHERE
            field_option_id = @p1
            AND active = 1

    INSERT INTO field_option_values (id, field_option_id, option_value, active, created_by, created_at, changed_at)
        VALUES (NEWID(), @p1, @p4, 1, @p6, SYSDATETIME(), SYSDATETIME())
END