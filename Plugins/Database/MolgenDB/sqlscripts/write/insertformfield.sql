IF (NOT EXISTS (SELECT * FROM form_fields 
    WHERE
        form_id = @p1
        AND field_id = @p2
    ))
    INSERT INTO form_fields (form_id, field_id, field_mandatory, field_position, active, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5, @p6)
ELSE
BEGIN
    UPDATE form_fields SET field_mandatory = @p3, field_position = @p4, active = @p5, changed_at = SYSDATETIME()
        WHERE
            form_id = @p1
            AND field_id = @p2
            AND ((field_mandatory != @p3) OR (field_position != @p4) OR (active != @p5))
END