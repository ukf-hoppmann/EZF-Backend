DECLARE @fieldId UNIQUEIDENTIFIER = @p1;

SELECT DISTINCT relation.form_id
FROM form_form_fields relation
WHERE relation.field_id = @fieldId
  AND relation.active = 1;
