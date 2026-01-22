DECLARE @sortedFields TABLE (id uniqueidentifier, fname varchar(255), ftype varchar(16));
DECLARE @sortedvalues TABLE (patId uniqueidentifier, process_value_id uniqueidentifier, value varchar(255));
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
    WITH textValues AS (
        SELECT *
        FROM ProcessValueView
        WHERE
            fieldId IN (SELECT id FROM @sortedFields)        
    )
    INSERT INTO @sortedvalues (patId, process_value_id, value)
        SELECT tv.patientId, tv.process_value_id, tv.textValue
        FROM textValues tv
        WHERE
            tv.fieldId IN (SELECT DISTINCT id FROM @sortedFields)
END;

BEGIN
    IF (EXISTS (SELECT * FROM @sortedFields
    	WHERE
        	'date' IN (SELECT ftype FROM @sortedFields)
    ))
    WITH dateValues AS (
        SELECT *
        FROM ProcessValueView
        WHERE
            fieldId IN (SELECT id FROM @sortedFields)        
    )
    INSERT INTO @sortedvalues (patId, process_value_id, value)
        SELECT dv.patientId, dv.process_value_id, dv.datetimeValue
        FROM dateValues dv
        WHERE
            dv.fieldId IN (SELECT DISTINCT id FROM @sortedFields)
END;

BEGIN
    IF (EXISTS (SELECT * FROM @sortedFields
    	WHERE
        	'bool' IN (SELECT ftype FROM @sortedFields)
    ))
    WITH boolValues AS (
        SELECT *
        FROM ProcessValueView
        WHERE
            fieldId IN (SELECT id FROM @sortedFields)        
    )
    INSERT INTO @sortedvalues (patId, process_value_id, value)
        SELECT bv.patientId, bv.process_value_id, bv.boolValue
        FROM boolValues bv
        WHERE
            bv.fieldId IN (SELECT DISTINCT id FROM @sortedFields)
END;

BEGIN
    IF (EXISTS (SELECT * FROM @sortedFields
    	WHERE
			'integer' IN (SELECT ftype FROM @sortedFields)
             OR 'float' IN (SELECT ftype FROM @sortedFields)        
    ))
    WITH numberValues AS (
        SELECT *
        FROM ProcessValueView
        WHERE
            fieldId IN (SELECT id FROM @sortedFields)        
    )
    INSERT INTO @sortedvalues (patId, process_value_id, value)
        SELECT nv.patientId, nv.process_value_id, nv.numberValue
        FROM numberValues nv
        WHERE
            nv.fieldId IN (SELECT DISTINCT id FROM @sortedFields)
END;

BEGIN
    IF (EXISTS (SELECT * FROM @sortedFields
    	WHERE
        	'enum' IN (SELECT ftype FROM @sortedFields)
    ))
    WITH enumValues AS (
        SELECT *
        FROM ProcessValueView
        WHERE
            fieldId IN (SELECT id FROM @sortedFields)        
    )
    INSERT INTO @sortedvalues (patId, process_value_id, value)
        SELECT ev.patientId, ev.process_value_id, ev.enumValue
        FROM enumValues ev
        WHERE
            ev.fieldId IN (SELECT DISTINCT id FROM @sortedFields)
END;

