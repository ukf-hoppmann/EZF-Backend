IF (NOT EXISTS (SELECT * FROM patients
    WHERE
        first_name = @p1
        AND last_name = @p2
        AND primary_hospital_id = @p3
        AND date_of_birth = @p4
        AND sex = @p5        
    ))
    INSERT INTO patients (first_name, last_name, primary_hospital_id, date_of_birth, sex, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5, @p6)