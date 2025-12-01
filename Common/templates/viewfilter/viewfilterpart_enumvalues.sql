BEGIN
    WITH formValueIdList_enum AS (
        SELECT fv.form_value_id
        FROM enum_values fv
        INNER JOIN enum_options eo ON 
            eo.id = fv.enum_id
            AND eo.active = 1
        WHERE
            eo.field_id IN (SELECT id FROM @filteredFields) 
            AND 'enum' IN (SELECT ftype FROM @filteredFields)
            {conjunction} ({datafilter})
            AND fv.active = 1
    )
    INSERT INTO {filteredPatientIdList} (id, formvalueId) 
	    SELECT fv.patient_id, fv.id
	    FROM form_values fv
	    WHERE 
	        fv.id IN (SELECT DISTINCT form_value_id FROM formValueIdList_enum)
	        AND fv.active = 1 
END;
