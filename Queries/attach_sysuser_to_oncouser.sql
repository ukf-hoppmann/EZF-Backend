DECLARE @SYSUSERID uniqueidentifier
DECLARE @ONCOUSERID uniqueidentifier

BEGIN
	WITH sysUserResultData AS (
         SELECT DISTINCT
             id
         FROM users
         WHERE
             username = 'test_generator'
     )
     SELECT @SYSUSERID = (SELECT id FROM sysUserResultData);
END;
BEGIN
	WITH oncoUserResultData AS (
         SELECT DISTINCT
             id
         FROM users
         WHERE
             username LIKE 'AD\\boerries%'
             OR username LIKE 'AD\falkenju%'
             OR username LIKE 'AD\kohnke%'
             OR username LIKE 'AD\hoppmann%'
             OR username LIKE 'AD\gassensj%'
             OR username LIKE 'AD\voigtfr%'
 	)
	SELECT @ONCOUSERID = (SELECT id FROM oncoUserResultData);
END;

BEGIN
	UPDATE users SET created_by = @ONCOUSERID
	    WHERE
          id = @ONCOUSERID
    
    UPDATE processes SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
          
	UPDATE process_values SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
          
	UPDATE process_forms SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID

	UPDATE patients SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID    
          
	UPDATE patient_identifiers SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
          
    UPDATE forms SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
          
    UPDATE form_values SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
          
    UPDATE form_fields SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
          
    UPDATE fields SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
          
    UPDATE enum_values SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
              
    UPDATE enum_options SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
          
    UPDATE datetime_values SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
          
    UPDATE boolean_values SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
              
    UPDATE number_values SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
          
    UPDATE text_values SET created_by = @ONCOUSERID
	    WHERE
          created_by = @SYSUSERID
END;

BEGIN
    UPDATE users SET username = username + ',ROL-ACL-EZFINDINGS-EZF-MV_Onco'
	    WHERE
          username LIKE 'AD%'
          AND (username NOT LIKE '%ROL-ACL-EZFINDINGS-EZF-MV_Onco')
          AND (username NOT LIKE '%ROL-ACL-EZFINDINGS-EZF-MV-HumGen')
END;