IF (NOT EXISTS (SELECT * FROM forms
    WHERE
        id = @p1
    ))
    INSERT INTO forms (id, form_name, form_label, active, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5)
ELSE
BEGIN
    UPDATE forms SET form_name = @p2, form_label = @p3, active = @p4, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND ((form_name != @p2) OR (form_label != @p3) OR (active != @p4))
END