IF (EXISTS (SELECT * FROM patient_identifiers
    WHERE
        patient_id = @p1    
        AND [type] = @p2
        AND value != @p3
    ))
    UPDATE patient_identifiers SET [value] = @p3
        WHERE
            patient_id = @p1    
            AND [type] = @p2
            AND value != @p3
ELSE
BEGIN
	IF (EXISTS (SELECT * FROM patient_identifiers
	    WHERE
	        patient_id = @p1 
	        AND [type] != @p2 
	        AND value = @p3
	    ))
	    UPDATE patient_identifiers SET [type] = @p2, changed_at = SYSDATETIME()
	        WHERE
	        patient_id = @p1 
	        AND [type] != @p2 
	        AND value = @p3
END
