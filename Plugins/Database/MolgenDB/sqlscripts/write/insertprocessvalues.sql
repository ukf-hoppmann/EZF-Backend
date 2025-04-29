IF (EXISTS (SELECT * FROM process_values 
    WHERE
            patient_id = @p1
            AND process_id = @p2
            AND created_by != @p4
    ))
    UPDATE process_values SET active = 0
        WHERE
            patient_id = @p1
            AND process_id = @p2
            AND created_by != @p4

INSERT INTO process_values (patient_id, process_id, current_step, created_by, active)
    VALUES (@p1, @p2, @p3, @p4, 1)