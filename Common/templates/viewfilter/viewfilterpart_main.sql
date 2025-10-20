DECLARE @filteredFields TABLE (id uniqueidentifier, fname varchar(255), ftype varchar(16));
{declarations}
BEGIN
    WITH fieldIds AS (
    SELECT f.id, f.field_name, f.field_type
            FROM fields f 
            WHERE 
				({field_names})
				AND f.active = 1
    )
    INSERT INTO @filteredFields (id, fname, ftype) 
    	SELECT * FROM fieldIds
END;
{filteredPatientIdLists}
