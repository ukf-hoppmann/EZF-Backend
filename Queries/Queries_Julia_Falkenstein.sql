

/**
 * Retrive patients with
 * 	- Has Teilnahmeerklärung
 * 	- Does not have Probeneingang Keimbahn
 * 	- Teilnameerklärung > 7d
 */
WITH consent AS (
    SELECT
        fv.patient_id,
        CAST(MIN(d.start) AS date) AS consent_date
    FROM fields f
    JOIN datetime_values d ON d.field_id = f.id
    JOIN form_values fv ON fv.id = d.form_value_id
    WHERE f.field_name = N'Teilnahmeerklärung MV§64e'
      AND f.active = 1
      AND fv.active = 1
    GROUP BY fv.patient_id
),
germline AS (
    SELECT
        fv.patient_id,
        CAST(MIN(d.start) AS date) AS germline_date
    FROM fields f
    JOIN datetime_values d ON d.field_id = f.id
    JOIN form_values fv ON fv.id = d.form_value_id
    WHERE f.field_name = N'Probeneingang Keimbahn (falls WGS/WES)'
      AND f.active = 1
      AND fv.active = 1
    GROUP BY fv.patient_id
)
SELECT
    p.id                                  AS patient_id,
    p.primary_hospital_id,                     -- ggf. anpassen/entfernen
    p.last_name,
    p.first_name,
    p.date_of_birth ,
    c.consent_date,
    g.germline_date,                      -- wird hier NULL sein (wegen Filter unten)
    DATEDIFF(DAY, c.consent_date, CAST(GETDATE() AS date)) AS days_since_consent
FROM consent c
LEFT JOIN germline g
       ON g.patient_id = c.patient_id
JOIN patients p
     ON p.id = c.patient_id
WHERE g.germline_date IS NULL
  AND DATEDIFF(DAY, c.consent_date, CAST(GETDATE() AS date)) > 7
ORDER BY c.consent_date;



/**
 * Get all patients with missing Teilnahmeerklärung
 */

WITH consent AS (
    SELECT
        fv.patient_id,
        CAST(MAX(d.start) AS date) AS consent_date  -- latest, purely for proof (will be NULL below)
    FROM fields f
    JOIN datetime_values d ON d.field_id = f.id
    JOIN form_values fv    ON fv.id = d.form_value_id
    WHERE f.field_name = N'Teilnahmeerklärung MV§64e'
      AND f.active = 1
      AND fv.active = 1
    GROUP BY fv.patient_id
)
SELECT
    p.id              AS patient_id,
    p.primary_hospital_id ,
    p.last_name,
    p.first_name,
    p.date_of_birth ,
    c.consent_date        -- will be NULL for all returned rows
FROM patients p


LEFT JOIN consent c
       ON c.patient_id = p.id
WHERE c.patient_id IS NULL          -- keep only patients with NO Teilnahmeerklärung
ORDER BY p.last_name, p.first_name;




/**
 * Get all patients with an entry in "Einbestellung & MTB Abulanz"
**/


SELECT 
	p.primary_hospital_id,
	p.first_name , p.last_name , p.date_of_birth , p.sex , f.field_label  
FROM text_values tv
JOIN fields f
 	ON tv.field_id = f.id
JOIN form_values fv 
	ON tv.form_value_id = fv.id 
JOIN patients p 
	ON p.id  = fv.patient_id 
WHERE f.field_name = 'Einbestellung & MTB Ambulanz'
  AND tv.value != '' AND f.active = 1 AND tv.active = 1  AND fv.active = 1


/**
 * Get all patients where
 * 	- has entry in "Einschluss"
 *  - no entry in "Wieder-Vorstellung"
 *  - > 28 Days since Einschluss 
**/


WITH einschluss AS (
    SELECT
        fv.patient_id,
        CAST(MAX(d.[start]) AS date) AS einschluss_max_date
    FROM fields f
    JOIN datetime_values d ON d.field_id = f.id
    JOIN form_values fv    ON fv.id = d.form_value_id
    WHERE f.field_name = N'Einschluss MV§64e im MTB'
      AND f.active = 1
      AND fv.active = 1
      AND d.active = 1
    GROUP BY fv.patient_id
),
wiedervorstellung AS (
    SELECT
        fv.patient_id,
        CAST(MAX(d.[start]) AS date) AS wiedervorstellung_date
    FROM fields f
    JOIN datetime_values d ON d.field_id = f.id
    JOIN form_values fv    ON fv.id = d.form_value_id
    WHERE f.field_name = N'Wieder-Vorstellung MTB'
      AND f.active = 1
      AND fv.active = 1
      AND d.active = 1
    GROUP BY fv.patient_id
)
SELECT
    p.id AS patient_id,
    p.primary_hospital_id,
    p.last_name,
    p.first_name,
    p.date_of_birth,
    e.einschluss_max_date,
    DATEDIFF(DAY, e.einschluss_max_date, CAST(GETDATE() AS date)) AS days_since_einschluss,
    w.wiedervorstellung_date   -- will be NULL for the correct patients
FROM einschluss e
JOIN patients p
  ON p.id = e.patient_id
LEFT JOIN wiedervorstellung w
  ON w.patient_id = e.patient_id
WHERE w.wiedervorstellung_date IS NULL
  AND DATEDIFF(DAY, e.einschluss_max_date, CAST(GETDATE() AS date)) > 28
ORDER BY e.einschluss_max_date;



/**
 *  Get Patients where:
 * 		- has entry in Probeneingang Tumor
 * 		- OR has entry in Probeneingang Keimbahn
 * 		- has no entry in Befund
 * 		- Max [Tumor.start, Keimbahn.start] > 28 Tage
 */


WITH tumor AS (
    SELECT
        fv.patient_id,
        CAST(MAX(d.[start]) AS date) AS tumor_first
    FROM fields f
    JOIN datetime_values d ON d.field_id = f.id
    JOIN form_values fv    ON fv.id = d.form_value_id
    WHERE f.field_name = N'Probeneingang Tumor'
      AND f.active = 1 AND fv.active = 1 AND d.active = 1
    GROUP BY fv.patient_id
),
germline AS (
    SELECT
        fv.patient_id,
        CAST(MAX(d.[start]) AS date) AS germline_first
    FROM fields f
    JOIN datetime_values d ON d.field_id = f.id
    JOIN form_values fv    ON fv.id = d.form_value_id
    WHERE f.field_name = N'Probeneingang Keimbahn (falls WGS/WES)'
      AND f.active = 1 AND fv.active = 1 AND d.active = 1
    GROUP BY fv.patient_id
),
befund AS (
    SELECT DISTINCT fv.patient_id
    FROM fields f
    JOIN datetime_values d ON d.field_id = f.id
    JOIN form_values fv    ON fv.id = d.form_value_id
    WHERE f.field_name = N'Befund (inkl. Auswertung, Plausibilitätsprüfung)'
      AND f.active = 1 AND fv.active = 1 AND d.active = 1
),
intake AS (  -- collect whichever exists
    SELECT patient_id, tumor_first    AS intake_date FROM tumor
    UNION ALL
    SELECT patient_id, germline_first AS intake_date FROM germline
),
intake_min AS (
    SELECT patient_id, CAST(MIN(intake_date) AS date) AS first_intake
    FROM intake
    GROUP BY patient_id
)
SELECT
    p.id AS patient_id,
    p.primary_hospital_id,
    p.last_name,
    p.first_name,
    p.date_of_birth,
    t.tumor_first,
    g.germline_first,
    im.first_intake AS earliest_intake,
    DATEDIFF(DAY, im.first_intake, CAST(GETDATE() AS date)) AS days_since_earliest
FROM intake_min im
JOIN patients p       ON p.id = im.patient_id                -- has Tumor OR Keimbahn
LEFT JOIN befund b    ON b.patient_id = im.patient_id        -- must have NO Befund
LEFT JOIN tumor t     ON t.patient_id = im.patient_id
LEFT JOIN germline g  ON g.patient_id = im.patient_id
WHERE b.patient_id IS NULL
  AND DATEDIFF(DAY, im.first_intake, CAST(GETDATE() AS date)) > 28
ORDER BY im.first_intake;



