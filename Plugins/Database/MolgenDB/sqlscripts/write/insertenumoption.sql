IF (NOT EXISTS (SELECT * FROM enum_options
    WHERE
        field_id = @p1
        AND enum_option = @p2
        AND active = 1
    ))
    INSERT INTO enum_options (field_id, enum_option, enum_position, created_by, active)
        VALUES (@p1, @p2, @p3, @p4, 1)
ELSE
BEGIN
    UPDATE enum_options SET enum_option = @p2, changed_at = SYSDATETIME()
        WHERE
            field_id = @p1
            AND enum_position = @p3
            AND enum_option != @p2
            AND active = 1
END