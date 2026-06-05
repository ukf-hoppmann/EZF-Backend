IF (EXISTS (SELECT * FROM form_form_values 
    WHERE
        id = @p1
        AND form_value_id = @p2
        AND child_form_value_id = @p3
        AND field_id = @p4
        AND active = @p5
    ))
    UPDATE form_form_values SET active = @p6, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND form_value_id = @p2
            AND child_form_value_id = @p3
            AND field_id = @p4
            AND active = @p5
