-- DECLARE @SYSUSERID uniqueidentifier
-- DECLARE @OLDFORMID uniqueidentifier
-- DECLARE @PNEWFORMID uniqueidentifier
-- DECLARE @PREVFORMNAME varchar(256)

-- BEGIN
--     WITH formListResultData AS (
--         SELECT DISTINCT
--             created_by AS userId
--         FROM forms frms
--         WHERE
--             id = @p1
--             AND active = 1
--     )
--     SELECT @SYSUSERID = (SELECT userId FROM formListResultData);
-- END;
-- BEGIN
--     WITH formListResultData AS (
--         SELECT DISTINCT
--             id AS formId
--         FROM forms frms
--         WHERE
--             id = @p1
--             AND active = 1
--     )
--     SELECT @OLDFORMID = (SELECT formId FROM formListResultData);
-- END;
-- BEGIN
--     WITH formListResultData AS (
--         SELECT DISTINCT
--             form_name AS formName
--         FROM forms frms
--         WHERE
--             id = @p1
--             AND active = 1
--     )
--     SELECT @PREVFORMNAME = (SELECT formName FROM formListResultData);
-- END;
-- BEGIN
--     WITH formListResultData AS (
--         SELECT DISTINCT
--             id AS formId
--             ,form_name AS formName
--         FROM forms frms
--         WHERE
--             id = @p1
--             AND active = 1
--     )
--     SELECT * FROM formListResultData
--     	WHERE
--     		formName = @PREVFORMNAME
--         UPDATE forms SET active = 0, form_name = (@PREVFORMNAME + '_invalid')
--             WHERE
--                 id = @p1
--                 AND active = 1
-- END;
-- BEGIN
-- 	INSERT INTO forms (form_name, form_label, created_by, active)
--         VALUES (@PREVFORMNAME, @PREVFORMNAME, @SYSUSERID, 1);
    
--     WITH formListResultData AS (
--         SELECT DISTINCT
--             id AS formId
--         FROM forms frms
--         WHERE
--             form_name = @PREVFORMNAME
--             AND active = 1
--     )
--     SELECT @PNEWFORMID = (SELECT formId FROM formListResultData);
-- END;


BEGIN
    IF (EXISTS (SELECT * FROM process_forms
        WHERE
            form_id = @p1
            AND process_id = @p2
            AND active = @p3
        ))
        UPDATE process_forms SET active = @p4
            WHERE
                form_id = @p1
                AND process_id = @p2
                AND active = @p3    
END;

BEGIN
    WITH processValueIdListResultData AS (
    SELECT DISTINCT
        process_value_id AS pvi
    FROM form_values fv
    INNER JOIN process_values procValues ON
        fv.process_value_id = procValues.id
    WHERE
        procValues.process_id = @p2
        AND fv.active = @p3
        AND procValues.active = 1
    )
    UPDATE form_values SET active = @p4
        WHERE
            form_values.process_value_id IN (SELECT * FROM processValueIdListResultData)
            AND form_values.form_id = @p1
            AND form_values.active = @p3
END;



-- BEGIN
--    WITH processValueIdListResultData AS (
--    SELECT DISTINCT
--        process_value_id AS pvi
--    FROM form_values fv
--    INNER JOIN process_values procValues ON
--        fv.process_value_id = procValues.id
--     WHERE
--         procValues.process_id = @p2
--         AND fv.active = 0
--         and procValues.active = 1
--     )
--     UPDATE process_values SET active = 0
--         WHERE
--             process_values.id IN (SELECT * FROM processValueIdListResultData)
--             AND process_values.process_id = @p2
--             AND process_values.active = 1
-- END;
