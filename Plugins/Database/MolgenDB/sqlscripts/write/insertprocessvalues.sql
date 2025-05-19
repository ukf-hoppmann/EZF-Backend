IF (EXISTS (SELECT * FROM process_values 
    WHERE
            id = @p1
            AND patient_id = @p2
            AND process_id = @p3
            AND created_by != @p5
    ))
    UPDATE process_values SET active = 0
        WHERE
            id = @p1
            AND patient_id = @p2
            AND process_id = @p3
            AND created_by != @p5

INSERT INTO process_values (id, patient_id, process_id, current_step, created_by, active)
    VALUES (@p1, @p2, @p3, @p4, @p5, 1)