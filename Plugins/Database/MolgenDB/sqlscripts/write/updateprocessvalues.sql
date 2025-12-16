IF (EXISTS (SELECT * FROM process_values 
    WHERE
        id = @p1
        AND patient_id = @p2
        AND process_id = @p3
    ))
    UPDATE process_values SET current_step = @p4, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND patient_id = @p2
            AND process_id = @p3
