IF (NOT EXISTS (SELECT * FROM process_values 
    WHERE
        id = @p1
        AND patient_id = @p2
        AND process_id = @p3
        AND active = 1
    ))
    INSERT INTO process_values (id, patient_id, process_id, current_step, active, created_by, created_at)
        VALUES (@p1, @p2, @p3, @p4, 1, @p5, @p6)
ELSE
BEGIN
    DECLARE @existingcurrentStep INT
    SET @existingcurrentStep =
        (SELECT TOP 1 processvalues.current_step
        FROM process_values AS processvalues
            WHERE
                id = @p1
                AND patient_id = @p2
                AND process_id = @p3
                AND active = 1)

    IF (@existingcurrentStep != @p4)
    BEGIN
        UPDATE process_values SET active = 0, changed_at = SYSDATETIME()
            WHERE
                id = @p1
                AND patient_id = @p2
                AND process_id = @p3
                AND active = 1

        INSERT INTO process_values (id, patient_id, process_id, current_step, active, created_by, created_at, changed_at)
            VALUES (NEWID(), @p2, @p3, @p4, 1, @p5, @p6, SYSDATETIME())
    END
END