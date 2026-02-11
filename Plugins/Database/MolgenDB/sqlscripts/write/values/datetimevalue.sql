IF (NOT EXISTS (SELECT * FROM datetime_values 
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND active = 1
    ))
    INSERT INTO datetime_values (form_value_id, field_id, [start], created_by, active)
        VALUES (@p1, @p2, @p3, @p4, 1)
ELSE 
BEGIN
    DECLARE @existingValue DATETIME
    SET @existingValue =
        (SELECT TOP 1 datetimes.[start]
        FROM datetime_values AS datetimes
            WHERE
                form_value_id = @p1
                AND field_id = @p2
                AND active = 1)

    IF (@existingValue != @p3)
    BEGIN
        UPDATE datetime_values SET active = 0, changed_at = SYSDATETIME()
            WHERE
                form_value_id = @p1
                AND field_id = @p2
                AND active = 1

        INSERT INTO datetime_values (id, form_value_id, field_id, [start], created_by, active, created_at, changed_at)
            VALUES (NEWID(), @p1, @p2, @p3, @p4, 1, SYSDATETIME(), SYSDATETIME())
    END
END