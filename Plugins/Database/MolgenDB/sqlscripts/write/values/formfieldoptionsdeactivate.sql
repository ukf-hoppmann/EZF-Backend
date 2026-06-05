DECLARE @formFieldId UNIQUEIDENTIFIER;
DECLARE @pivotFormId UNIQUEIDENTIFIER = @p1;
DECLARE @pivotFieldId UNIQUEIDENTIFIER = @p2;
DECLARE @optionname VARCHAR(256) = LOWER(@p3);
DECLARE @fieldId UNIQUEIDENTIFIER = @p4;

SET @formFieldId =
    (SELECT TOP 1 ff.id
    FROM form_fields AS ff
        WHERE
            ff.form_id = @pivotFormId
            AND ff.field_id = @pivotFieldId
            AND ff.active = 1);

DECLARE @existingOptionId UNIQUEIDENTIFIER =
    (SELECT TOP 1 id
    FROM field_options AS fo
    WHERE
        fo.option_name = @optionname
        AND fo.active = 1);

IF (@inactiveExistingOptionId IS NOT NULL)
    UPDATE ffo SET ffo.active = 0, ffo.changed_at = SYSDATETIME()
    FROM form_field_options AS ffo
    INNER JOIN form_fields ff ON
        ff.id = ffo.form_field_id
    WHERE
        ffo.field_option_id = @existingOptionId
        AND (@formFieldId IS NULL OR ffo.form_field_id = @formFieldId)
        AND (@formFieldId IS NULL OR ff.id = @formFieldId)
        AND ff.field_id = @fieldId

