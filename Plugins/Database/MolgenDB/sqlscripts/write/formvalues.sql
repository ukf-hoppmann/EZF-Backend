IF (EXISTS (SELECT * FROM form_values 
    WHERE
            process_value_id = @p1
            AND form_id = @p2
            AND patient_id = @p3
            AND created_by != @p4
    ))
    UPDATE form_values SET active = 0
        WHERE
            process_value_id = @p1
            AND form_id = @p2
            AND patient_id = @p3
            AND created_by != @p4

IF (NOT EXISTS (SELECT * FROM form_values 
        WHERE
            process_value_id = @p1
            AND form_id = @p2
            AND patient_id = @p3
            AND created_by = @p4
    ))
    INSERT INTO form_values (process_value_id, form_id, patient_id, created_by, active)
    VALUES (@p1, @p2, @p3, @p4, 1)
    