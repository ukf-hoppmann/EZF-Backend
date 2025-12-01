BEGIN
    WITH formValueIdList_bool AS (
        SELECT fv.form_value_id 
        FROM boolean_values fv 
        WHERE fv.field_id IN (SELECT id FROM @filteredFields) 
            AND 'bool' IN (SELECT ftype FROM @filteredFields)
            {conjunction} ({datafilter})
            AND fv.active = 1
    )
    INSERT INTO {filteredPatientIdList} (id, formvalueId) 
        SELECT fv.patient_id, fv.id
        FROM form_values fv
        WHERE 
        	fv.id IN (SELECT DISTINCT form_value_id FROM formValueIdList_bool)
            AND fv.active = 1 
END;
