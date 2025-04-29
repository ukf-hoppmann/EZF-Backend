IF (NOT EXISTS (SELECT * FROM forms
    WHERE
        form_name = @p1
    ))
    INSERT INTO forms (form_name, created_by)
        VALUES (@p1, @p2)