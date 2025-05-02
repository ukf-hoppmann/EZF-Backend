IF (EXISTS (SELECT * FROM users
    WHERE
            username = @p1
            AND first_name = @p2
            AND last_name = @p3
    ))
    UPDATE users SET created_by = @p4
        WHERE
            username = @p1
            AND first_name = @p2
            AND last_name = @p3