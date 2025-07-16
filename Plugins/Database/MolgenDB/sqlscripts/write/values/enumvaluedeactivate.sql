IF (EXISTS (SELECT * FROM form_values 
        WHERE
            id = @p1
            AND active = 1
    ))
BEGIN
    UPDATE enum_values SET active = 0
        WHERE
            form_value_id = @p1
            AND enum_id = @p2
            AND active = 1
END
