IF (NOT EXISTS (SELECT * FROM process_forms 
    WHERE
        process_id = @p1
        AND form_id = @p2
        AND active = 1
    ))
    INSERT INTO process_forms (process_id, form_id, form_position, created_by, active)
        VALUES (@p1, @p2, @p3, @p4, 1)
ELSE
BEGIN
    DECLARE @existingformPosition INT
    SET @existingformPosition =
        (SELECT TOP 1 processforms.form_position
        FROM process_forms AS processforms
            WHERE
                process_id = @p1
                AND form_id = @p2
                AND active = 1)

    IF (@existingformPosition != @p3)
    BEGIN
        UPDATE process_forms SET active = 0, changed_at = SYSDATETIME()
            WHERE
                process_id = @p1
                AND form_id = @p2
                AND form_position = @existingformPosition
                AND active = 1

        INSERT INTO process_forms (id, process_id, form_id, form_position, created_by, active, created_at, changed_at)
            VALUES (NEWID(), @p1, @p2, @p3, @p4, 1, SYSDATETIME(), SYSDATETIME())
    END
END