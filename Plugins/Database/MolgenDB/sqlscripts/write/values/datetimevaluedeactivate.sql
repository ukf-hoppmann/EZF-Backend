IF (EXISTS (SELECT * FROM form_values 
        WHERE
            id = @p1
            AND active = 1
    ))
BEGIN
    IF (NOT EXISTS (SELECT * FROM datetime_values 
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND active = 0
        ))
        INSERT INTO datetime_values (form_value_id, field_id, [start], created_by, active)
            VALUES (@p1, @p2, '1970-01-01', @p3, 0)
    ELSE
        UPDATE datetime_values SET active = 0
            WHERE
                form_value_id = @p1
                AND field_id = @p2
                AND active = 1
END