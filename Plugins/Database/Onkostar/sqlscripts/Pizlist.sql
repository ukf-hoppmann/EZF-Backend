WITH tmpTable AS (
SELECT DISTINCT
	p.id
	,p.patienten_id AS piz
	,MIN(tk.datum) AS conferencedate
	,e.datum AS consentdate
	,p.angelegt_am AS 'created'
	,p.bearbeitet_am AS 'changed'
	,e.bwhealthcloud AS 'consented'
	,prc.geloescht AS 'deleted'
FROM patient p
INNER JOIN prozedur prc ON
	p.mpi_id = prc.mpi_id
INNER JOIN dk_cccf_zpm_einwilligung_v2 e ON
	e.id = prc.id
INNER JOIN prozedur prc_tk ON
	p.mpi_id = prc_tk.mpi_id
INNER JOIN dk_cccf_zpm_tumorkonferenz tk ON
	tk.id = prc_tk.id
WHERE
	p.personenstamm = 1
	AND tk.datum IS NOT NULL
	AND e.datum IS NOT NULL
	AND prc.geloescht = 0
	AND e.bwhealthcloud = 0
GROUP BY
	p.patienten_id
	-- hiermit würden wir mehrfache Einwilligungen pro Patient ebenfalls berücksichtigen
	-- e.id
)

SELECT * FROM tmpTable
{OPTIONAL_WHERECLAUSE}
ORDER BY tmpTable.created ASC
{OPTIONAL_LIMIT}