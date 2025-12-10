IF (EXISTS (SELECT * FROM form_values 
        WHERE
            id = @p1
            AND active = 1
    ))
BEGIN
    DECLARE @existingEnumId UNIQUEIDENTIFIER
    SET @existingEnumId =
        (SELECT TOP 1 enumvalues.enum_id
        FROM enum_values AS enumvalues
            INNER JOIN enum_options enumoptions ON 
                enumoptions.id = enumvalues.enum_id
                AND enumoptions.active = 1
            WHERE
                enumvalues.form_value_id = @p1
                AND enumoptions.field_id = @p2
                AND enumvalues.active = 1)

    UPDATE enum_values SET active = 0, changed_at = SYSDATETIME()
        WHERE
            form_value_id = @p1
            AND enum_id = @existingEnumId
            AND active = 1
END
