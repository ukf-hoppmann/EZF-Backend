IF (EXISTS (SELECT * FROM process_values 
    WHERE
        id = @p1
        AND patient_id = @p2
        AND process_id = @p3
    ))
    UPDATE process_values SET current_step = @p4, active = @p5
        WHERE
            id = @p1
            AND patient_id = @p2
            AND process_id = @p3
