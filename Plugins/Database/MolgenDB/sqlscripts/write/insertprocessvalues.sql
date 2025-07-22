IF (NOT EXISTS (SELECT * FROM process_values 
    WHERE
        id = @p1
        AND patient_id = @p2
        AND process_id = @p3
        AND current_step = @p4
        AND active = 1
    ))
    INSERT INTO process_values (id, patient_id, process_id, current_step, created_by, created_at, active)
        VALUES (@p1, @p2, @p3, @p4, @p5, @p6, 1)
ELSE
BEGIN
    INSERT INTO process_values (patient_id, process_id, current_step, created_by, created_at, active)
        VALUES (@p2, @p3, @p4, @p5, @p6, 0)

    UPDATE process_values SET current_step = @p4
        WHERE
            id = @p1
            AND patient_id = @p2
            AND process_id = @p3
            AND current_step != @p4
            AND active = 1
END