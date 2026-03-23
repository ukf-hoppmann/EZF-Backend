DECLARE @formFieldId UNIQUEIDENTIFIER

SET @formFieldId =
    (SELECT TOP 1 ff.id
    FROM form_fields AS ff
        WHERE
            ff.form_id = @p1
            AND ff.field_id = @p2
            AND ff.active = 1)


IF (EXISTS (SELECT * FROM fields 
        WHERE
            id = @p2
            AND active = 1
    ))
BEGIN
    DECLARE @existingFieldOptionId UNIQUEIDENTIFIER
    SET @existingFieldOptionId =
        (SELECT TOP 1 formfieldoptions.field_option_id
        FROM form_field_options AS formfieldoptions
            INNER JOIN field_options fieldoptions ON 
                fieldoptions.id = formfieldoptions.field_option_id
                AND fieldoptions.active = 1
            WHERE
                formfieldoptions.form_field_id = @formFieldId
                AND fieldoptions.field_id = @p2
                AND formfieldoptions.active = 1)

    UPDATE form_field_options SET active = 0, changed_at = SYSDATETIME()
        WHERE
            form_field_id = @formFieldId
            AND field_option_id = @existingFieldOptionId
            AND active = 1
END
