IF (NOT EXISTS (SELECT * FROM enum_options
    WHERE
        id = @p1
        AND field_id = @p2
    ))
    INSERT INTO enum_options (id, field_id, enum_option, enum_position, active, created_by)
        VALUES (@p1, @p2, @p3, @p4, 1, @p6)
ELSE
BEGIN
    UPDATE enum_options SET enum_option = @p3, enum_position = @p4, active = @p5, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND field_id = @p2
            AND (enum_option != @p3 OR enum_position != @p4 OR active != @p5)  
END