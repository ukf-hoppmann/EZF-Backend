IF (EXISTS (SELECT * FROM form_values 
        WHERE
            id = @p1
            AND active = 1
    ))
BEGIN
    -- IF (NOT EXISTS (SELECT * FROM number_values 
    --     WHERE
    --         form_value_id = @p1
    --         AND field_id = @p2
    --         AND active = 0
    --     ))
    --     INSERT INTO number_values (form_value_id, field_id, [value], created_by, active)
    --         VALUES (@p1, @p2, 0.0, @p3, 0)
    -- ELSE
    UPDATE number_values SET active = 0, changed_at = SYSDATETIME()
        WHERE
            form_value_id = @p1
            AND field_id = @p2
            AND active = 1
END