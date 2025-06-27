IF (NOT EXISTS (SELECT * FROM fields
    WHERE
        field_name = @p1
        AND field_type = @p4
    ))
    INSERT INTO fields (field_name, field_label, field_abbreviation, field_type, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5)