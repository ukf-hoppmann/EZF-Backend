IF (EXISTS (SELECT * FROM form_values 
    WHERE
        id = @p1
        AND process_value_id = @p2
        AND form_id = @p3
        AND patient_id = @p4
        AND active = @p5
    ))
    UPDATE form_values SET active = @p6, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND process_value_id = @p2
            AND form_id = @p3
            AND patient_id = @p4
            AND active = @p5
