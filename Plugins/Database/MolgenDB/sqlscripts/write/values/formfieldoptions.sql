DECLARE @formFieldId UNIQUEIDENTIFIER

SET @formFieldId =
    (SELECT TOP 1 ff.id
    FROM form_fields AS ff
        WHERE
            ff.form_id = @p1
            AND ff.field_id = @p2
            AND ff.active = 1)

IF (NOT EXISTS (SELECT * FROM form_field_options 
        WHERE
            field_option_id = @p3
            AND active = 1
    ))
    INSERT INTO form_field_options (form_field_id, field_option_id, created_by, active)
        VALUES (@formFieldId, @p3, @p4, 1)
