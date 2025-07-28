IF (NOT EXISTS (SELECT * FROM process_forms 
    WHERE
        process_id = @p1
        AND form_id = @p2
        AND form_position = @p3
        AND active = 1
    ))
    INSERT INTO process_forms (process_id, form_id, form_position, created_by, active)
        VALUES (@p1, @p2, @p3, @p4, 1)
ELSE
BEGIN
    UPDATE process_forms SET form_position = @p3
        WHERE
            process_id = @p1
            AND form_id = @p2
            AND form_position != @p3
            AND active = 1
END