UPDATE enum_values SET active = 0
    WHERE
        form_value_id = @p1
        AND enum_id = @p2
        AND created_by = @p3
        AND active = 1