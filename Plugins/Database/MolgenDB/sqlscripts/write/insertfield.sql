IF (NOT EXISTS (SELECT * FROM fields
    WHERE
        id = @p1
    ))
    INSERT INTO fields (id, field_name, field_label, field_abbreviation, field_type, active, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5, @p6, @p7)
ELSE
BEGIN
    UPDATE fields SET field_name = @p2, field_label = @p3, active = @p6, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND ((field_name != @p2) OR (field_label != @p3) OR (active != @p6))
END