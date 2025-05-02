IF (NOT EXISTS (SELECT * FROM datetime_values 
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND created_by = @p4
    ))
    INSERT INTO datetime_values (form_value_id, field_id, [start], created_by, active)
    VALUES (@p1, @p2, @p3, @p4, 1)
ELSE 
BEGIN
IF (EXISTS (SELECT * FROM datetime_values 
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND [start] != @p3
            AND created_by = @p4
    ))
    UPDATE datetime_values SET [start] = @p3
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND created_by = @p4
            AND active = 1
END