IF (EXISTS (SELECT * FROM form_values 
    WHERE
        patient_id = @p1
        AND process_value_id = @p2
        AND active = 1
    ))
    UPDATE form_values SET process_value_id = @p3
        WHERE
            patient_id = @p1
            AND process_value_id = @p2
            AND active = 1
