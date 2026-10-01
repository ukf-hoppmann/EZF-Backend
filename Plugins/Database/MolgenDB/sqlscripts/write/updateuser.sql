IF (EXISTS (SELECT * FROM users
    WHERE
        username = @p1
    ))
    UPDATE users SET first_name = @p2, last_name = @p3
        WHERE
            username = @p1
