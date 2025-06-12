IF (EXISTS (SELECT * FROM patients
    WHERE
        id = @p1
    ))
    UPDATE patients SET first_name = @p2, last_name = @p3, primary_hospital_id = @p4, date_of_birth = @p5, sex = @p6
        WHERE
            id = @p1
