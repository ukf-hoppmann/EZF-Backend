DECLARE @filteredPatientIdList TABLE (patId uniqueidentifier)

BEGIN
	WITH fieldId AS (
		SELECT f.id, f.field_name, f.field_type
		FROM fields f 
		WHERE 
			({field_names})
			AND f.active = 1
	){formvalue_subqueries}

	INSERT INTO @filteredPatientIdList (patId) 
	SELECT fv.patient_id
	FROM form_values fv 
	WHERE 
		{formvalues_whereclause}
		AND fv.active = 1
END;
