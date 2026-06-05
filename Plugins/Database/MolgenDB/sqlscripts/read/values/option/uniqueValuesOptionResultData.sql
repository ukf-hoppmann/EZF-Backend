DECLARE @fieldId UNIQUEIDENTIFIER = @p1;
DECLARE @savedOptioNname VARCHAR(256) = NULL;
DECLARE @uniqueOptionName VARCHAR(256) = LOWER(@p2);

SET @savedOptioNname =
    (SELECT TOP 1 fo.option_name
    FROM field_options AS fo
    INNER JOIN field_field_options ffo ON
        ffo.field_option_id = fo.id
    WHERE
        ffo.field_id = @fieldId
        AND LOWER(fo.option_name) = @uniqueOptionName
        AND fo.active = 1
        AND ffo.active = 1);

IF (@savedOptioNname IS NOT NULL)
BEGIN
    DECLARE @fieldType VARCHAR(256);
    SET @fieldType =
        (SELECT TOP 1 flds.field_type
        FROM fields AS flds
        WHERE
            id = @fieldId
            AND active = 1);
    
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
    ELSE IF (@fieldType = 'date') OR (@fieldType = 'datetime')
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
                ev.enum_id AS uniqueValue
            FROM enum_values ev
            INNER JOIN enum_options eo ON
            	eo.id = ev.enum_id
            INNER JOIN form_values fv ON
                fv.id = ev.form_value_id
            WHERE
                eo.field_id = @fieldId
                AND eo.active = 1
                AND ev.active = 1
                AND fv.active = 1
            )
            SELECT DISTINCT uniqueFieldValuesOption.*, @fieldType AS fieldType FROM uniqueFieldValuesOption
    END
END