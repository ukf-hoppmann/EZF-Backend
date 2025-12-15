IF (NOT EXISTS (SELECT * FROM patient_identifiers
    WHERE
        patient_id = @p1
        AND [type] = @p2
        AND value = @p3
    ))
    INSERT INTO patient_identifiers (patient_id, [type], value, created_by)
        VALUES (@p1, @p2, @p3, @p4)
ELSE
BEGIN
    UPDATE patient_identifiers SET [type] = @p2, value = @p3, changed_at = SYSDATETIME()
        WHERE
            patient_id = @p1
            AND (([type] != @p2) OR (value != @p3))
END