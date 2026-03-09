IF (NOT EXISTS (SELECT * FROM field_options
    WHERE
        id = @p1
        AND field_id = @p2
    ))
    INSERT INTO field_options (id, field_id, option_name, active, created_by)
        VALUES (@p1, @p2, @p3, 1, @p5)
ELSE
BEGIN
    UPDATE field_options SET option_name = @p3, active = @p4, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND field_id = @p2
            AND (option_name != @p3 OR active != @p4)  
END