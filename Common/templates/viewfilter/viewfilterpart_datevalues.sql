BEGIN
    WITH formValueIdList_date AS (
        SELECT fv.form_value_id 
        FROM datetime_values fv
        WHERE fv.field_id IN (SELECT id FROM @filteredFields) 
            AND 'date' IN (SELECT ftype FROM @filteredFields)
            {conjunction} ({datafilter})
            AND fv.active = 1
    )
    INSERT INTO {filteredPatientIdList} (patId) 
	    SELECT fv.patient_id
	    FROM form_values fv
	    WHERE 
	    	fv.id IN (SELECT DISTINCT * FROM formValueIdList_date)
	        AND fv.active = 1 
END;
