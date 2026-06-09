DECLARE @fieldId UNIQUEIDENTIFIER = @p2;
DECLARE @optionname VARCHAR(256) = LOWER(@p3);
DECLARE @value VARCHAR(256) = LOWER(@p4);

IF (NOT EXISTS (SELECT * FROM field_options
    WHERE
        option_name = @optionname
    ))
    INSERT INTO field_options (id, option_name, active, created_by)
        VALUES (@p1, @optionname, 1, @p5)

DECLARE @existingOptionId UNIQUEIDENTIFIER =
    (SELECT TOP 1 id
    FROM field_options AS fo
    WHERE
        fo.option_name = @optionname
        AND fo.active = 1);

IF (NOT EXISTS (SELECT * FROM field_field_options
    WHERE
        field_option_id = @existingOptionId
        AND field_id = @fieldId
    ))
    INSERT INTO field_field_options (field_option_id, field_id, active, created_by)
        VALUES (@existingOptionId, @fieldId, 1, @p5)

IF (@value = 'false')
    UPDATE ffo SET ffo.active = 0, ffo.changed_at = SYSDATETIME()
    FROM field_field_options AS ffo
    WHERE
        ffo.field_option_id = @existingOptionId
        AND ffo.field_id = @fieldId
        AND ffo.active = 1
ELSE IF (@value = 'true')
    UPDATE ffo SET ffo.active = 1, ffo.changed_at = SYSDATETIME()
    FROM field_field_options AS ffo
    WHERE
        ffo.field_option_id = @existingOptionId
        AND ffo.field_id = @fieldId
        AND ffo.active = 0



