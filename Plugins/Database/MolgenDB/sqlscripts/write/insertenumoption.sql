IF (NOT EXISTS (SELECT * FROM enum_options
    WHERE
        id = @p1
        AND field_id = @p2
        AND enum_option = @p3
        AND active = 1
    ))
    INSERT INTO enum_options (id, field_id, enum_option, enum_position, created_by, active)
        VALUES (@p1, @p2, @p3, @p4, @p5, 1)
ELSE
BEGIN
    UPDATE enum_options SET enum_option = @p3, enum_position = @p4, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND field_id = @p2
            AND (enum_option != @p3 OR enum_position = @p4)
            AND active = 1
END