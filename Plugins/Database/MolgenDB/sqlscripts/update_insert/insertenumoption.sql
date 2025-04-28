IF (NOT EXISTS (SELECT * FROM enum_options
    WHERE
        field_id = @p1
        AND enum_option = @p2
    ))
    INSERT INTO enum_options (field_id, enum_option, enum_position, created_by)
        VALUES (@p1, @p2, @p3, @p4)