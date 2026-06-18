DECLARE @formId UNIQUEIDENTIFIER = @p1;
DECLARE @fieldId UNIQUEIDENTIFIER = @p2;
DECLARE @saveProcessValueId UNIQUEIDENTIFIER = NULL;
DECLARE @uniqueOptionName VARCHAR(256) = LOWER(@p3);

DECLARE @savedOptioNname VARCHAR(256) =
    (SELECT TOP 1 fo.option_name
    FROM field_options AS fo
    INNER JOIN field_field_options ffo ON
        ffo.field_option_id = fo.id
    INNER JOIN form_field_options fffo ON
        fffo.field_option_id = fo.id
    INNER JOIN form_fields ff ON
        ff.id = fffo.form_field_id
    WHERE
        ff.form_id = @formId
        AND ffo.field_id = @fieldId
        AND fo.option_name = @uniqueOptionName
        AND fo.active = 1
        AND ffo.active = 1
        AND fffo.active = 1);

IF (@savedOptioNname IS NOT NULL)
BEGIN
    DECLARE @fieldType VARCHAR(256);
    SET @fieldType =
        (SELECT TOP 1 flds.field_type
        FROM fields AS flds
        WHERE
            id = @fieldId
            AND active = 1);
    
    SET @saveProcessValueId =
        (SELECT TOP 1 pv.id
        FROM process_values AS pv
        INNER JOIN form_values AS fv ON
            fv.process_value_id = pv.id
        WHERE
            pv.id = @p4
            AND fv.form_id = @formId
            AND pv.active = 1
            AND fv.active = 1);

    IF (@fieldType = 'float') OR (@fieldType = 'int')
    BEGIN
        WITH uniqueFieldValuesOption AS (
            SELECT DISTINCT
                CONVERT(NVARCHAR(128), nv.value) AS uniqueValue
            FROM number_values nv
		 	INNER JOIN form_form_values ffv ON
				ffv.child_form_value_id = nv.form_value_id
			INNER JOIN form_values fv ON
				fv.id = ffv.child_form_value_id
			INNER JOIN form_fields ff ON
				ff.form_id = fv.form_id
			INNER JOIN patients pat ON
				pat.id = fv.patient_id
			WHERE
				fv.form_id = @formId
				AND ff.field_id = @fieldId
				AND ffv.active = 1
				AND fv.active = 1
				AND ff.active = 1
                AND nv.active = 1
                AND (@saveProcessValueId IS NULL OR fv.process_value_id = @saveProcessValueId)
            )
            SELECT DISTINCT uniqueFieldValuesOption.*, @fieldType AS fieldType FROM uniqueFieldValuesOption
    END
    ELSE IF (@fieldType = 'date') OR (@fieldType = 'datetime')
    BEGIN
        WITH uniqueFieldValuesOption AS (
            SELECT DISTINCT
                CONVERT(NVARCHAR(10), dtv.[start], 121) AS uniqueValue
            FROM date_values dtv
		 	INNER JOIN form_form_values ffv ON
				ffv.child_form_value_id = dtv.form_value_id
			INNER JOIN form_values fv ON
				fv.id = ffv.child_form_value_id
			INNER JOIN form_fields ff ON
				ff.form_id = fv.form_id
			INNER JOIN patients pat ON
				pat.id = fv.patient_id
			WHERE
				fv.form_id = @formId
				AND ff.field_id = @fieldId
				AND ffv.active = 1
				AND fv.active = 1
				AND ff.active = 1
                AND dtv.active = 1
                AND (@saveProcessValueId IS NULL OR fv.process_value_id = @saveProcessValueId)
            )
            SELECT DISTINCT uniqueFieldValuesOption.*, @fieldType AS fieldType FROM uniqueFieldValuesOption
    END
    ELSE IF (@fieldType = 'str')
    BEGIN
        WITH uniqueFieldValuesOption AS (
            SELECT DISTINCT
                tv.value AS uniqueValue
            FROM text_values tv
		 	INNER JOIN form_form_values ffv ON
				ffv.child_form_value_id = tv.form_value_id
			INNER JOIN form_values fv ON
				fv.id = ffv.child_form_value_id
			INNER JOIN form_fields ff ON
				ff.form_id = fv.form_id
			INNER JOIN patients pat ON
				pat.id = fv.patient_id
			WHERE
				fv.form_id = @formId
				AND ff.field_id = @fieldId
				AND ffv.active = 1
				AND fv.active = 1
				AND ff.active = 1
                AND tv.active = 1
                AND (@saveProcessValueId IS NULL OR fv.process_value_id = @saveProcessValueId)
            )
            SELECT DISTINCT uniqueFieldValuesOption.*, @fieldType AS fieldType FROM uniqueFieldValuesOption
    END
    ELSE IF (@fieldType = 'bool')
    BEGIN
        WITH uniqueFieldValuesOption AS (
            SELECT DISTINCT
                CONVERT(NVARCHAR(8), bv.value) AS uniqueValue
            FROM booolean_values bv
 		 	INNER JOIN form_form_values ffv ON
				ffv.child_form_value_id = bv.form_value_id
			INNER JOIN form_values fv ON
				fv.id = ffv.child_form_value_id
			INNER JOIN form_fields ff ON
				ff.form_id = fv.form_id
			INNER JOIN patients pat ON
				pat.id = fv.patient_id
			WHERE
				fv.form_id = @formId
				AND ff.field_id = @fieldId
				AND ffv.active = 1
				AND fv.active = 1
				AND ff.active = 1
                AND bv.active = 1
                AND (@saveProcessValueId IS NULL OR fv.process_value_id = @saveProcessValueId)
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
 		 	INNER JOIN form_form_values ffv ON
				ffv.child_form_value_id = ev.form_value_id
			INNER JOIN form_values fv ON
				fv.id = ffv.child_form_value_id
				AND fv.id = ev.form_value_id
			INNER JOIN form_fields ff ON
				ff.form_id = fv.form_id
			INNER JOIN patients pat ON
				pat.id = fv.patient_id
            WHERE
                fv.form_id = @formId            
                AND eo.field_id = @fieldId
                AND eo.active = 1
                AND ev.active = 1
   				AND ffv.active = 1
				AND fv.active = 1
				AND ff.active = 1
                AND (@saveProcessValueId IS NULL OR fv.process_value_id = @saveProcessValueId)
            )
            SELECT DISTINCT uniqueFieldValuesOption.*, @fieldType AS fieldType FROM uniqueFieldValuesOption
    END
END