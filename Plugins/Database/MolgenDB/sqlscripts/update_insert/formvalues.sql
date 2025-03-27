SET TRANSACTION ISOLATION LEVEL REPEATABLE READ;
BEGIN TRANSACTION

    IF (EXISTS (SELECT * FROM form_values 
            WHERE
                process_id = @p1
                AND form_id = @p2
                AND patient_id= @p3
        ))
        UPDATE form_values SET active = @p5
            WHERE
                process_id = @p1
                AND form_id = @p2
                AND patient_id = @p3
    ELSE
        INSERT INTO form_values (process_id, form_id, patient_id, created_by, active)
        VALUES (@p1, @p2, @p3, @p4, @p5)

COMMIT TRANSACTION