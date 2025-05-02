IF (NOT EXISTS (SELECT * FROM patients
    WHERE
        first_name = @p1
        AND last_name = @p2
        AND date_of_birth = @p3
        AND sex = @p4        
    ))
    INSERT INTO patients (first_name, last_name, date_of_birth, sex, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5)