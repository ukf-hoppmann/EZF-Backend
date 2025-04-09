IF (EXISTS (SELECT * FROM process_values 
    WHERE
        patient_id = @p2
        AND process_id = @p3
        AND created_by = @p5
    ))
    UPDATE process_values SET current_step = @p4
        WHERE
            id = @p1
            AND patient_id = @p2
            AND process_id = @p3
            AND created_by = @p5
