-- Insert form value for parent and child form and form_form_value entry if both form values are active
BEGIN
IF (NOT EXISTS (SELECT * FROM form_values
    WHERE
        id = @p1
        AND form_id = @p2
        AND process_value_id = @p5
        AND patient_id = @p6
        AND active = 1
    ))
    INSERT INTO form_values (id, form_id, process_value_id, patient_id, created_by, active)
        VALUES (@p1, @p2, @p5, @p6, @p8, 1)
END

-- Child form value and form_form_value entry will only be created if parent form value exists and is active
BEGIN
IF (NOT EXISTS (SELECT * FROM form_values
    WHERE
        id = @p3
        AND form_id = @p4
        AND process_value_id = @p5
        AND patient_id = @p6
        AND active = 1
    ))
    INSERT INTO form_values (id, form_id, process_value_id, patient_id, created_by, active)
        VALUES (@p3, @p4, @p5, @p6, @p8, 1)
END

-- Form form value entry will only be created if parent and child form value exist and are active
IF (EXISTS (SELECT * FROM form_values
    WHERE
        id = @p1
        AND active = 1
    )) AND (EXISTS (SELECT * FROM form_values
    WHERE
        id = @p3
        AND active = 1
    )) 
BEGIN
    -- Form form value entry will only be created if parent and child form value exist and are active
    IF (NOT EXISTS (SELECT * FROM form_form_values
        WHERE
            form_value_id = @p1
            AND child_form_value_id = @p3
            AND field_id = @p7
            AND active = 1
        ))
        INSERT INTO form_form_values (form_value_id, child_form_value_id, field_id, created_by, active)
            VALUES (@p1, @p3, @p7, @p8, 1)
    ELSE
    BEGIN
        UPDATE form_form_values SET active = 0, changed_at = SYSDATETIME()
            WHERE
                form_value_id = @p1
                AND child_form_value_id = @p3
                AND field_id = @p7
                AND active = 1

        INSERT INTO form_form_values (id, form_value_id, child_form_value_id, field_id, created_by, active, created_at, changed_at)
            VALUES (NEWID(), @p1, @p3, @p7, @p8, 1, SYSDATETIME(), SYSDATETIME())
    END
END

