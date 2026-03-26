IF (NOT EXISTS (SELECT * FROM form_values 
    WHERE
        id = @p1
        AND process_value_id = @p2
        AND form_id = @p3
        AND patient_id = @p4
        AND active = 1
    ))
    INSERT INTO form_values (id, process_value_id, form_id, patient_id, created_by, active)
        VALUES (@p1, @p2, @p3, @p4, @p5, 1)
