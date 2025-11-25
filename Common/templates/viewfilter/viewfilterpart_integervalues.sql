BEGIN
    WITH formValueIdList_integer AS (
        SELECT fv.form_value_id 
        FROM number_values fv 
        WHERE fv.field_id IN (SELECT id FROM @filteredFields) 
            AND 'integer' IN (SELECT ftype FROM @filteredFields)
            {conjunction} ({datafilter})
            AND fv.active = 1
    )
    INSERT INTO {filteredPatientIdList} (id, formvalueId) 
        SELECT fv.patient_id, fv.id
        FROM form_values fv
        WHERE 
        	fv.id IN (SELECT DISTINCT form_value_id FROM formValueIdList_integer)
            AND fv.active = 1 
END;
