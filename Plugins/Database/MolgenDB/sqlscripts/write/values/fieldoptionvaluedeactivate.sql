IF (EXISTS (SELECT * FROM field_option_values 
        WHERE
            field_option_id = @p1
            AND active = 1
    ))
BEGIN
    UPDATE field_option_values SET active = 0, changed_at = SYSDATETIME()
        WHERE
            field_option_id = @p1
            AND active = 1
END