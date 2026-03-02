IF (NOT EXISTS (SELECT * FROM process_forms 
    WHERE
        process_id = @p1
        AND form_id = @p2
    ))
    INSERT INTO process_forms (process_id, form_id, form_position, active, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5)
ELSE
BEGIN
    UPDATE process_forms SET form_position = @p3, active = @p4, changed_at = SYSDATETIME()
        WHERE
            process_id = @p1
            AND form_id = @p2
            AND (form_position != @p3 OR active != @p4)
END