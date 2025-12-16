IF (EXISTS (SELECT * FROM form_values 
        WHERE
            id = @p1
            AND active = 1
    ))
BEGIN
    -- IF (NOT EXISTS (SELECT * FROM text_values 
    --     WHERE
    --         form_value_id = @p1
    --         AND field_id = @p2
    --         AND active = 1
    --     ))
    UPDATE text_values SET active = 0, changed_at = SYSDATETIME()
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND active = 1
END