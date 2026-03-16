-- parent form value id = @p1
-- child form value id = @p2

IF (NOT EXISTS (SELECT * FROM form_values
    WHERE
        id = @p2
        AND process_value_id = @p3
        AND form_id = @p4
        AND patient_id = @p5
        AND active = 1
    ))
    INSERT INTO form_values (id, process_value_id, form_id, patient_id, created_by, active)
        VALUES (@p2, @p3, @p4, @p5, @p7, 1)

IF (NOT EXISTS (SELECT * FROM form_form_values 
    WHERE
        form_value_id = @p1
        AND child_form_value_id = @p2
        AND field_id = @p6
        AND active = 1
    ))
    INSERT INTO form_form_values (form_value_id, child_form_value_id, field_id, created_by, active)
        VALUES (@p1, @p2, @p6, @p7, 1)
ELSE
BEGIN
    UPDATE form_form_values SET active = 0, changed_at = SYSDATETIME()
        WHERE
            form_value_id = @p1
            AND child_form_value_id = @p2
            AND field_id = @p6
            AND active = 1

    INSERT INTO form_form_values (id, form_value_id, child_form_value_id, field_id, created_by, active, created_at, changed_at)
        VALUES (NEWID(), @p1, @p2, @p6, @p7, 1, SYSDATETIME(), SYSDATETIME())
END
