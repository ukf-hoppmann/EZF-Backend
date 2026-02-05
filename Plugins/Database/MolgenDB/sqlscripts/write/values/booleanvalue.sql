IF (NOT EXISTS (SELECT * FROM boolean_values 
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND active = 1
    ))
    INSERT INTO boolean_values (form_value_id, field_id, [value], created_by, active)
        VALUES (@p1, @p2, @p3, @p4, 1)
ELSE
BEGIN
    DECLARE @existingValue BIT
    SET @existingValue =
        (SELECT TOP 1 booleans.[value]
        FROM boolean_values AS booleans
            WHERE
                form_value_id = @p1
                AND field_id = @p2
                AND active = 1)

    IF (@existingValue != @p3)
    BEGIN
        UPDATE boolean_values SET active = 0, changed_at = SYSDATETIME()
            WHERE
                form_value_id = @p1
                AND field_id = @p2
                AND active = 1

        INSERT INTO boolean_values (id, form_value_id, field_id, [value], created_by, active, created_at, changed_at)
            VALUES (NEWID(), @p1, @p2, @p3, @p4, 1, SYSDATETIME(), SYSDATETIME())
    END
END
