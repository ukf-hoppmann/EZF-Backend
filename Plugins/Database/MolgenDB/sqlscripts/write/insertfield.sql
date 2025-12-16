IF (NOT EXISTS (SELECT * FROM fields
    WHERE
        field_name = @p2
    ))
    INSERT INTO fields (id, field_name, field_label, field_abbreviation, field_type, created_by, active)
        VALUES (@p1, @p2, @p3, @p4, @p5, @p6, 1)
ELSE
BEGIN
    UPDATE fields SET field_label = @p3, active = @p7, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND field_name = @p2
            AND ((field_label != @p3) OR (active != @p7))

END