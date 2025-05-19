IF (EXISTS (SELECT * FROM patients
    WHERE
        id = @p1
        AND (first_name != @p2
        OR last_name != @p3
        OR primary_hospital_id != @p4
        OR date_of_birth != @p5
        OR sex != @p6)     
    ))
    UPDATE patients SET first_name = @p2, last_name = @p3, primary_hospital_id = @p4, date_of_birth = @p5, sex = @p6
        WHERE
            id = @p1
