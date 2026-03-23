DECLARE @savedFieldOptionId UNIQUEIDENTIFIER
DECLARE @formFieldId UNIQUEIDENTIFIER

SET @formFieldId =
    (SELECT TOP 1 ff.id
    FROM form_fields AS ff
        WHERE
            ff.form_id = @p1
            AND ff.field_id = @p2
            AND ff.active = 1)

SET @savedFieldOptionId =
    (SELECT TOP 1 formfieldoptions.field_option_id
    FROM form_field_options AS formfieldoptions
        INNER JOIN field_options fieldoptions ON 
            fieldoptions.id = formfieldoptions.field_option_id
            AND fieldoptions.active = 1
        INNER JOIN form_fields formFields ON 
            formFields.id = formfieldoptions.form_field_id
            AND formFields.active = 1
        WHERE
            fieldoptions.id = @p3
            AND formfieldoptions.active = 1)

DECLARE @changedFieldOptionId UNIQUEIDENTIFIER
SET @changedFieldOptionId = 
    (SELECT TOP 1 fieldoptions.id
    FROM field_options AS fieldoptions
        WHERE
            fieldoptions.field_id = @p2
            AND fieldoptions.id = @p3
            AND fieldoptions.active = 1)

IF (@savedFieldOptionId IS NULL AND @changedFieldOptionId IS NOT NULL)
    INSERT INTO form_field_options (form_field_id, field_option_id, created_by, active)
        VALUES (@formFieldId, @changedFieldOptionId, @p4, 1)
ELSE
BEGIN
    IF (@savedFieldOptionId != @changedFieldOptionId)
    BEGIN
        UPDATE form_field_options SET active = 0, changed_at = SYSDATETIME()
            WHERE
                form_field_id = @formFieldId
                AND field_option_id = @savedFieldOptionId
                AND active = 1

       INSERT INTO form_field_options (form_field_id, field_option_id, created_by, active, created_at, changed_at)
           VALUES (@formFieldId, @changedFieldOptionId, @p4, 1, SYSDATETIME(), SYSDATETIME())
    END
END