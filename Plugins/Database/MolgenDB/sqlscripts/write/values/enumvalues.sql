
IF (NOT EXISTS (SELECT * FROM enum_values 
    WHERE
        form_value_id = @p1
        AND enum_id = @p2
        AND active = 1
    ))
    INSERT INTO enum_values (form_value_id, enum_id, created_by, active)
        VALUES (@p1, @p2, @p3, 1)
ELSE
BEGIN
    INSERT INTO enum_values (form_value_id, enum_id, created_by, active)
        VALUES (@p1, @p2, @p3, 0)

    UPDATE enum_values SET enum_id = @p2
        WHERE
            form_value_id = @p1
            AND enum_id != @p2
            AND active = 1
END