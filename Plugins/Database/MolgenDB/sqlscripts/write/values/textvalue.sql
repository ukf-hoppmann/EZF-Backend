IF (NOT EXISTS (SELECT * FROM text_values 
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND active = 1
    ))
    INSERT INTO text_values (form_value_id, field_id, [value], created_by, active)
        VALUES (@p1, @p2, @p3, @p4, 1)
ELSE
BEGIN
    INSERT INTO text_values (form_value_id, field_id, [value], created_by, active)
        VALUES (@p1, @p2, @p3, @p4, 0)

    UPDATE text_values SET [value] = @p3
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND [value] != @p3
            AND active = 1
END