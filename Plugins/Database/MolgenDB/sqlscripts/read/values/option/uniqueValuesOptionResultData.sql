DECLARE @fieldId UNIQUEIDENTIFIER = @p1;
DECLARE @savedOptioNname VARCHAR(256) = NULL;
DECLARE @uniqueOptionName VARCHAR(256) = LOWER(@p2);

SET @savedOptioNname =
    (SELECT TOP 1 fo.option_name
    FROM field_options AS fo
    WHERE
        field_id = @fieldId
        AND LOWER(option_name) = @uniqueOptionName
        AND active = 1)

IF (@savedOptioNname IS NOT NULL)
BEGIN
    DECLARE @fieldType VARCHAR(256);
    SET @fieldType =
        (SELECT TOP 1 flds.field_type
        FROM fields AS flds
        WHERE
            id = @fieldId
            AND active = 1)
    
    IF (@fieldType = 'float') OR (@fieldType = 'int')
    BEGIN
        WITH uniqueFieldValuesOption AS (
            SELECT DISTINCT
                CONVERT(NVARCHAR(128), numvalues.value) AS uniqueValue
            FROM number_values numvalues
            INNER JOIN form_values fv ON
                fv.id = numvalues.form_value_id
            WHERE
                numvalues.field_id = @fieldId
                AND numvalues.active = 1
                AND fv.active = 1
            )
            SELECT DISTINCT uniqueFieldValuesOption.*, @fieldType AS fieldType FROM uniqueFieldValuesOption
    END
    ELSE IF (@fieldType = 'date')
    BEGIN
        WITH uniqueFieldValuesOption AS (
            SELECT DISTINCT
                CONVERT(NVARCHAR(48), dtvalues.[start]) AS uniqueValue
            FROM date_values dtvalues
            INNER JOIN form_values fv ON
                fv.id = dtvalues.form_value_id
            WHERE
                dtvalues.field_id = @fieldId
                AND dtvalues.active = 1
                AND fv.active = 1
            )
            SELECT DISTINCT uniqueFieldValuesOption.*, @fieldType AS fieldType FROM uniqueFieldValuesOption
    END
    ELSE IF (@fieldType = 'str')
    BEGIN
        WITH uniqueFieldValuesOption AS (
            SELECT DISTINCT
                txvalues.value AS uniqueValue
            FROM text_values txvalues
            INNER JOIN form_values fv ON
                fv.id = txvalues.form_value_id
            WHERE
                txvalues.field_id = @fieldId
                AND txvalues.active = 1
                AND fv.active = 1
            )
            SELECT DISTINCT uniqueFieldValuesOption.*, @fieldType AS fieldType FROM uniqueFieldValuesOption
    END
    ELSE IF (@fieldType = 'bool')
    BEGIN
        WITH uniqueFieldValuesOption AS (
            SELECT DISTINCT
                CONVERT(NVARCHAR(8), boolvalues.value) AS uniqueValue
            FROM booolean_values boolvalues
            INNER JOIN form_values fv ON
                fv.id = boolvalues.form_value_id
            WHERE
                boolvalues.field_id = @fieldId
                AND boolvalues.active = 1
                AND fv.active = 1
            )
            SELECT DISTINCT uniqueFieldValuesOption.*, @fieldType AS fieldType FROM uniqueFieldValuesOption
    END
    ELSE IF (@fieldType = 'enum')
    BEGIN
        WITH uniqueFieldValuesOption AS (
            SELECT DISTINCT
                enumoptions.enum_option AS uniqueValue
            FROM enum_options enumoptions
            INNER JOIN enum_values ev ON
            	ev.enum_id = enumoptions.id
            INNER JOIN form_values fv ON
                fv.id = ev.form_value_id
            WHERE
                enumoptions.field_id = @fieldId
                AND enumoptions.active = 1
                AND ev.active = 1
                AND fv.active = 1
            )
            SELECT DISTINCT uniqueFieldValuesOption.*, @fieldType AS fieldType FROM uniqueFieldValuesOption
    END
END