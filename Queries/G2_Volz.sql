
-- Might be working, couldn't be checked jet since there is currently no data available

SELECT DISTINCT
  p.primary_hospital_id,
  CASE 
    WHEN grz_start >= kdk_start THEN grz_start 
    ELSE kdk_start 
  END AS later_start
FROM dbo.form_values fv
JOIN dbo.patients       p      ON p.id = fv.patient_id
JOIN dbo.fields         f_grz  ON f_grz.field_name = N'Daten an GRZ' AND f_grz.active = 1
JOIN dbo.fields         f_kdk  ON f_kdk.field_name = N'Daten an KDK' AND f_kdk.active = 1
OUTER APPLY (
  SELECT TOP (1) dv.[start] AS grz_start
  FROM dbo.datetime_values dv
  WHERE dv.form_value_id = fv.id
    AND dv.field_id      = f_grz.id
    AND dv.active        = 1
    AND dv.[start]       IS NOT NULL
  ORDER BY dv.[start] DESC
) A
OUTER APPLY (
  SELECT TOP (1) dv.[start] AS kdk_start
  FROM dbo.datetime_values dv
  WHERE dv.form_value_id = fv.id
    AND dv.field_id      = f_kdk.id
    AND dv.active        = 1
    AND dv.[start]       IS NOT NULL
  ORDER BY dv.[start] DESC
) B
WHERE fv.active = 1                -- falls vorhanden
  AND A.grz_start IS NOT NULL
  AND B.kdk_start IS NOT NULL;