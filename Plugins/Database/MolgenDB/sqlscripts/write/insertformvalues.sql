-- BEGIN
--     IF (EXISTS (SELECT * FROM form_values 
--         WHERE
--             process_value_id = @p1
--             AND form_id = @p2
--             AND patient_id = @p3
--             AND active = 1
--         ))
--         INSERT INTO form_values (process_value_id, form_id, patient_id, created_by, active)
--             VALUES (@p1, @p2, @p3, @p4, 0)
-- END

-- BEGIN
--     INSERT INTO form_values (process_value_id, form_id, patient_id, created_by, active)
--         VALUES (@p1, @p2, @p3, @p4, 1)
-- END
INSERT INTO form_values (process_value_id, form_id, patient_id, created_by, active)
    VALUES (@p1, @p2, @p3, @p4, @p5)
