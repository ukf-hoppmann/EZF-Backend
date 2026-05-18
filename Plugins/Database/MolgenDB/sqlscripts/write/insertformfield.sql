IF (NOT EXISTS (SELECT * FROM form_fields 
    WHERE
        form_id = @p1
        AND field_id = @p2
    ))
    INSERT INTO form_fields (form_id, field_id, field_mandatory, field_position, active, created_by)
        VALUES (@p1, @p2, 0, @p3, @p4, @p5)
ELSE
BEGIN
    UPDATE form_fields SET field_position = @p3, active = @p4, changed_at = SYSDATETIME()
        WHERE
            form_id = @p1
            AND field_id = @p2
            AND ((field_position != @p3) OR (active != @p4))
END