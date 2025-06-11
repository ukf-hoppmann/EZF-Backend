IF (NOT EXISTS (SELECT * FROM forms
    WHERE
        id = @p1
        AND form_name = @p2
    ))
    INSERT INTO forms (id, form_name, created_by, active)
        VALUES (@p1, @p2, @p3, 1)