IF (NOT EXISTS (SELECT * FROM process_forms 
    WHERE
        id = @p1
        AND process_id = @p2
        AND form_id = @p3
        AND form_position = @p4
        AND active = 1
    ))
    INSERT INTO process_forms (id, process_id, form_id, form_position, created_by, active)
        VALUES (@p1, @p2, @p3, @p4, @p5, 1)
ELSE
BEGIN
    UPDATE process_forms SET form_position = @p4
        WHERE
            id = @p1
            AND process_id = @p2
            AND form_id = @p3
            AND form_position != @p4
            AND active = 1
END