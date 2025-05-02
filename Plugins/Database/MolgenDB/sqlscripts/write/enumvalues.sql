
IF (NOT EXISTS (SELECT * FROM enum_values 
        WHERE
            form_value_id = @p1
            AND enum_id = @p2
            AND created_by = @p3
    ))
    INSERT INTO enum_values (form_value_id, enum_id, created_by, active)
    VALUES (@p1, @p2, @p3, 1)
ELSE
BEGIN
    IF (EXISTS (SELECT * FROM enum_values 
        WHERE
            form_value_id = @p1
            AND enum_id = @p2
            AND created_by = @p3
        ))
        UPDATE enum_values SET active = 1
            WHERE
                form_value_id = @p1
                AND enum_id = @p2
                AND created_by = @p3

END