SELECT * FROM users
WHERE
    username LIKE (@p1 + '%')