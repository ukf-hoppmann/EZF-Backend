IF (NOT EXISTS (SELECT * FROM patients
    WHERE
        id = @p1
        AND primary_hospital_id = @p4
    ))
    INSERT INTO patients (id, first_name, last_name, primary_hospital_id, date_of_birth, sex, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5, @p6, @p7)