IF (EXISTS (SELECT * FROM patients
    WHERE
        id = @p1
        AND (first_name != @p2
        OR last_name != @p3
        OR date_of_birth != @p4
        OR sex != @p5)     
    ))
    UPDATE patients SET first_name = @p2, last_name = @p3, date_of_birth = @p4, sex = @p5
        WHERE
            id = @p1
