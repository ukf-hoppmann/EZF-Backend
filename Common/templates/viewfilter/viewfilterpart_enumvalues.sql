    {formvalueidlisttype} AS (
        SELECT fv.form_value_id
        FROM enum_values fv
        INNER JOIN enum_options eo ON 
	        eo.id = fv.enum_id
            AND eo.active = 1
        WHERE fv.enum_id IN (SELECT id FROM fieldId) 
            AND {datatype} IN (SELECT field_type FROM fieldId)
            {conjunction} ({datafilter})
    )