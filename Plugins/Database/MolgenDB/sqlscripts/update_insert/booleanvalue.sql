IF (NOT EXISTS (SELECT * FROM boolean_values 
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND created_by = @p4
    ))
    INSERT INTO boolean_values (form_value_id, field_id, [value], created_by, active)
    VALUES (@p1, @p2, @p3, @p4, 1)
ELSE
BEGIN
    IF (EXISTS (SELECT * FROM boolean_values 
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND [value] != @p3
            AND created_by = @p4
    ))
    UPDATE boolean_values SET [value] = @p3
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND created_by = @p4
            AND active = 1
END