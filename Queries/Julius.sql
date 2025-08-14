SELECT p.primary_hospital_id, dv.[start] 
FROM fields f
JOIN datetime_values dv ON dv.field_id = f.id AND dv.active = 1
JOIN form_values fv     ON fv.id       = dv.form_value_id AND fv.active = 1
JOIN patients p         ON p.id        = fv.patient_id 
WHERE f.field_name = N'Vorstellung MTB'
  AND f.active = 1;