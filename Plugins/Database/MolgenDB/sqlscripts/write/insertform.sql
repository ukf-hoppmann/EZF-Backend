IF (NOT EXISTS (SELECT * FROM forms
    WHERE
        form_name = @p2
    ))
    INSERT INTO forms (id, form_name, form_label, created_by, active)
        VALUES (@p1, @p2, @p3, @p4, 1)
ELSE
BEGIN
    UPDATE forms SET form_label = @p3, active = @p5, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND form_name = @p2
            AND ((form_label != @p3) OR (active != @p5))
END