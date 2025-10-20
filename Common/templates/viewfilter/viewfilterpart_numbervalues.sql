BEGIN
    WITH formValueIdList_number AS (
        SELECT fv.form_value_id 
        FROM number_values fv 
        WHERE fv.field_id IN (SELECT id FROM @filteredFields) 
            AND 'float' IN (SELECT ftype FROM @filteredFields)
            {conjunction} ({datafilter})
            AND fv.active = 1
    )
    INSERT INTO {filteredPatientIdList} (patId) 
        SELECT fv.patient_id
        FROM form_values fv
        WHERE 
        	fv.id IN (SELECT DISTINCT * FROM formValueIdList_number)
            AND fv.active = 1 
END;
