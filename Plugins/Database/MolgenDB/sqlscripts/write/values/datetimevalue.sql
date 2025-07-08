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
    INSERT INTO datetime_values (form_value_id, field_id, [start], created_by, active)
        VALUES (@p1, @p2, @p3, @p4, 0)

    UPDATE datetime_values SET [start] = @p3
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND [start] != @p3
            AND active = 1
END