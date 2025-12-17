IF (NOT EXISTS (SELECT * FROM forms
    WHERE
        id = @p1
        AND active = 1
    ))
    INSERT INTO forms (id, form_name, form_label, created_by, active)
        VALUES (@p1, @p2, @p3, @p4, 1)
ELSE
BEGIN
    UPDATE forms SET form_name = @p2, form_label = @p3, active = @p5, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND ((form_name != @p2) OR (form_label != @p3) OR (active != @p5))
            AND active = 1
END