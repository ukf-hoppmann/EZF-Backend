IF (NOT EXISTS (SELECT * FROM form_form_fields 
    WHERE
        form_id = @p1
        AND field_id = @p2
        AND active = 1
    ))
    INSERT INTO form_form_fields (form_id, field_id, created_by, active)
        VALUES (@p1, @p2, @p3, 1)
ELSE
BEGIN
    UPDATE form_form_fields SET active = 0, changed_at = SYSDATETIME()
        WHERE
            form_id = @p1
            AND field_id = @p2
            AND active = 1

    INSERT INTO form_form_fields (id, form_id, field_id, created_by, active, created_at, changed_at)
        VALUES (NEWID(), @p1, @p2, @p3, 1, SYSDATETIME(), SYSDATETIME())
END