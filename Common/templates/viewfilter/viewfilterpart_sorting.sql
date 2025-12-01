DECLARE @sortedFields TABLE (id uniqueidentifier, fname varchar(255), ftype varchar(16));
DECLARE @sortedvalues TABLE (patId uniqueidentifier, form_value_id uniqueidentifier, value varchar(255));
DECLARE @sortedfieldId uniqueidentifier = {FIELDID};
DECLARE @descTextOrder CHAR(4) = {DIRECTION};
DECLARE @IsDescOrder bit = -1

IF @descTextOrder = 'DESC'
	SET @IsDescOrder = 1
ELSE
	SET @IsDescOrder = 0

BEGIN
    WITH fieldIds AS (
    SELECT f.id, f.field_name, f.field_type
            FROM fields f 
            WHERE 
				f.id = @sortedfieldId
				AND f.active = 1
    )
    INSERT INTO @sortedFields (id, fname, ftype) 
    	SELECT * FROM fieldIds
END;

BEGIN
	IF (EXISTS (SELECT * FROM @sortedFields 
    	WHERE
			'str' IN (SELECT ftype FROM @sortedFields)
	))		
    WITH formValueIdList_text AS (
        SELECT * 
        FROM text_values fv 
        WHERE fv.field_id IN (SELECT id FROM @sortedFields) 
            AND fv.active = 1
    )
    INSERT INTO @sortedvalues (patId, form_value_id, value) 
        SELECT fv.patient_id, tv.form_value_id, tv.value
        FROM formValueIdList_text tv
        INNER JOIN form_values fv ON
        	fv.id = tv.form_value_id
        INNER JOIN patients pat ON
        	pat.id = fv.patient_id
        WHERE 
        	tv.field_id IN (SELECT DISTINCT id FROM @sortedFields)
            AND tv.active = 1
        ORDER BY
            CASE WHEN @IsDescOrder = 1 THEN tv.value ELSE '' END DESC,
            CASE WHEN @IsDescOrder = 0 THEN tv.value ELSE '' END ASC
END;

BEGIN
	IF (EXISTS (SELECT * FROM @sortedFields 
    	WHERE
			'date' IN (SELECT ftype FROM @sortedFields)
	))		
    WITH formValueIdList_date AS (
        SELECT * 
        FROM datetime_values fv 
        WHERE fv.field_id IN (SELECT id FROM @sortedFields) 
            AND fv.active = 1
    )
    INSERT INTO @sortedvalues (patId, form_value_id, value) 
        SELECT fv.patient_id, dv.form_value_id, dv.[start]
        FROM formValueIdList_date dv
        INNER JOIN form_values fv ON
        	fv.id = dv.form_value_id
        INNER JOIN patients pat ON
        	pat.id = fv.patient_id
        WHERE 
        	dv.field_id IN (SELECT DISTINCT id FROM @sortedFields)
            AND dv.active = 1
        ORDER BY
            CASE WHEN @IsDescOrder = 1 THEN dv.[start] ELSE '' END DESC,
            CASE WHEN @IsDescOrder = 0 THEN dv.[start] ELSE '' END ASC
END;

BEGIN
	IF (EXISTS (SELECT * FROM @sortedFields 
    	WHERE
			'bool' IN (SELECT ftype FROM @sortedFields)
	))		
    WITH formValueIdList_bool AS (
        SELECT * 
        FROM boolean_values fv 
        WHERE fv.field_id IN (SELECT id FROM @sortedFields) 
            AND fv.active = 1
    )
    INSERT INTO @sortedvalues (patId, form_value_id, value) 
        SELECT fv.patient_id, bv.form_value_id, bv.value
        FROM formValueIdList_bool bv
        INNER JOIN form_values fv ON
        	fv.id = bv.form_value_id
        INNER JOIN patients pat ON
        	pat.id = fv.patient_id
        WHERE 
        	bv.field_id IN (SELECT DISTINCT id FROM @sortedFields)
            AND bv.active = 1
        ORDER BY
            CASE WHEN @IsDescOrder = 1 THEN bv.value ELSE '' END DESC,
            CASE WHEN @IsDescOrder = 0 THEN bv.value ELSE '' END ASC
END;

BEGIN
	IF (EXISTS (SELECT * FROM @sortedFields 
    	WHERE
			'integer' IN (SELECT ftype FROM @sortedFields)
			OR 'float' IN (SELECT ftype FROM @sortedFields)
	))		
    WITH formValueIdList_number AS (
        SELECT * 
        FROM number_values fv 
        WHERE fv.field_id IN (SELECT id FROM @sortedFields) 
            AND fv.active = 1
    )
    INSERT INTO @sortedvalues (patId, form_value_id, value) 
        SELECT fv.patient_id, nv.form_value_id, nv.value
        FROM formValueIdList_number nv
        INNER JOIN form_values fv ON
        	fv.id = nv.form_value_id
        INNER JOIN patients pat ON
        	pat.id = fv.patient_id
        WHERE 
        	nv.field_id IN (SELECT DISTINCT id FROM @sortedFields)
            AND nv.active = 1
        ORDER BY
            CASE WHEN @IsDescOrder = 1 THEN nv.value ELSE '' END DESC,
            CASE WHEN @IsDescOrder = 0 THEN nv.value ELSE '' END ASC
END;

BEGIN
	IF (EXISTS (SELECT * FROM @sortedFields 
    	WHERE
			'enum' IN (SELECT ftype FROM @sortedFields)
	))		
    WITH formValueIdList_enum AS (
        SELECT fv.*, eo.enum_option AS value, eo.field_id AS field_id 
        FROM enum_values fv
        INNER JOIN enum_options eo ON 
            eo.id = fv.enum_id
            AND eo.active = 1
        WHERE eo.field_id IN (SELECT id FROM @sortedFields)
            AND fv.active = 1
    )
    INSERT INTO @sortedvalues (patId, form_value_id, value) 
        SELECT fv.patient_id, ev.form_value_id, ev.value
        FROM formValueIdList_enum ev
        INNER JOIN form_values fv ON
        	fv.id = ev.form_value_id
        INNER JOIN patients pat ON
        	pat.id = fv.patient_id
        WHERE 
        	ev.field_id IN (SELECT DISTINCT id FROM @sortedFields)
            AND ev.active = 1
        ORDER BY
            CASE WHEN @IsDescOrder = 1 THEN ev.value ELSE '' END DESC,
            CASE WHEN @IsDescOrder = 0 THEN ev.value ELSE '' END ASC
END;