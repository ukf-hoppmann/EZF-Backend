BEGIN
    WITH formValueIdList_date AS (
        SELECT fv.form_value_id 
        FROM datetime_values fv
        WHERE fv.field_id IN (SELECT id FROM @filteredFields) 
            AND 'date' IN (SELECT ftype FROM @filteredFields)
            {conjunction} ({datafilter})
            AND fv.active = 1
    )
    INSERT INTO {filteredPatientIdList} (id, formvalueId) 
	    SELECT fv.patient_id, fv.id
	    FROM form_values fv
	    WHERE 
	    	fv.id IN (SELECT DISTINCT form_value_id FROM formValueIdList_date)
	        AND fv.active = 1 
END;
