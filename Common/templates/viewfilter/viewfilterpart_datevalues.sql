    {formvalueidlisttype} AS (
        SELECT fv.form_value_id 
        FROM datetime_values fv
        WHERE fv.field_id IN (SELECT id FROM fieldId) 
            AND {datatype} IN (SELECT field_type FROM fieldId)
            {conjunction} ({datafilter})
    )