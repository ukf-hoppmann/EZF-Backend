IF (NOT EXISTS (SELECT * FROM patients
    WHERE
        primary_hospital_id = @p4
    ))
    INSERT INTO patients (id, first_name, last_name, primary_hospital_id, date_of_birth, sex, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5, @p6, @p7)
ELSE
BEGIN
    UPDATE patients SET first_name = @p2, last_name = @p3, primary_hospital_id = @p4, date_of_birth = @p5, sex = @p6, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND ((first_name != @p2) OR (last_name != @p3) OR (primary_hospital_id != @p4) OR (date_of_birth != @p5) OR (sex != @p6))
END