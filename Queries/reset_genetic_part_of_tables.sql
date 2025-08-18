-- remove all foreign keys and references

ALTER TABLE [IBSM-MOLGEN-DB].dbo.analyses DROP CONSTRAINT FK__analyses__create__483BA0F8;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.analyses DROP CONSTRAINT FK__analyses__file_i__47477CBF;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.analyses DROP CONSTRAINT FK__analyses__pipeli__46535886;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.analyses DROP CONSTRAINT FK__analyses__refere__455F344D;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.analysis_specific_variants DROP CONSTRAINT FK__analysis___analy__23C93658;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.analysis_specific_variants DROP CONSTRAINT FK__analysis___creat__24BD5A91;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.analysis_specific_variants DROP CONSTRAINT FK__analysis___tool___22D5121F;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.analysis_specific_variants DROP CONSTRAINT FK__analysis___varia__21E0EDE6;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.annotation_maps DROP CONSTRAINT FK__annotatio__analy__35E7E693;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.annotation_maps DROP CONSTRAINT FK__annotatio__annot__34F3C25A;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.annotations DROP CONSTRAINT FK__annotatio__creat__0A3E6E7F;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.biomarkers DROP CONSTRAINT FK__biomarker__varia__699C94C3;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.copy_number_variations DROP CONSTRAINT FK__copy_numb__varia__61FB72FB;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.files DROP CONSTRAINT FK__files__created_b__6F8A7843;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.fusions DROP CONSTRAINT FK__fusions__variant__577DE488;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.pipe_tool_maps DROP CONSTRAINT FK__pipe_tool__creat__2E7BCEF5;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.pipe_tool_maps DROP CONSTRAINT FK__pipe_tool__pipel__2C938683;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.pipe_tool_maps DROP CONSTRAINT FK__pipe_tool__tool___2D87AABC;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.pipelines DROP CONSTRAINT FK__pipelines__creat__763775D2;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.reference_genomes DROP CONSTRAINT FK__reference__creat__7CE47361;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.samples DROP CONSTRAINT FK__samples__created__3EB236BE;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.samples DROP CONSTRAINT FK__samples__patient__3DBE1285;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.seq_ana_maps DROP CONSTRAINT FK__seq_ana_m__analy__31233176;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.seq_ana_maps DROP CONSTRAINT FK__seq_ana_m__seque__321755AF;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.sequences DROP CONSTRAINT FK__sequences__creat__1B33F057;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.sequences DROP CONSTRAINT FK__sequences__file___1A3FCC1E;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.sequences DROP CONSTRAINT FK__sequences__sampl__194BA7E5;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.simple_variants DROP CONSTRAINT FK__simple_va__varia__4EE89E87;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.tools DROP CONSTRAINT FK__tools__created_b__039170F0;
ALTER TABLE [IBSM-MOLGEN-DB].dbo.variants DROP CONSTRAINT FK__variants__create__0FF747D5;

-- [IBSM-MOLGEN-DB].dbo.variants definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.variants;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.variants (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	created_by uniqueidentifier NOT NULL,
	CONSTRAINT PK__variants__3213E83FBBB2A5EB PRIMARY KEY (id),
	CONSTRAINT FK__variants__create__0FF747D5 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id)
);


-- [IBSM-MOLGEN-DB].dbo.annotations definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.annotations;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.annotations (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	annotation_name varchar(256) COLLATE Latin1_General_CI_AS NOT NULL,
	annotation_value varchar(1024) COLLATE Latin1_General_CI_AS NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	created_by uniqueidentifier NOT NULL,
	CONSTRAINT PK__annotati__3213E83F71BEE531 PRIMARY KEY (id),
	CONSTRAINT uq_mutation_annotation UNIQUE (annotation_name,annotation_value),
	CONSTRAINT FK__annotatio__creat__0A3E6E7F FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id)
);


-- [IBSM-MOLGEN-DB].dbo.biomarkers definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.biomarkers;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.biomarkers (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	variant_id uniqueidentifier NOT NULL,
	biomarker_name varchar(256) COLLATE Latin1_General_CI_AS NOT NULL,
	biomarker_value float NOT NULL,
	ci_lb float NOT NULL,
	ci_ub float NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__biomarke__3213E83F7AF9A71B PRIMARY KEY (id),
	CONSTRAINT uq_biomarkers UNIQUE (biomarker_name,biomarker_value,ci_lb,ci_ub),
	CONSTRAINT FK__biomarker__varia__699C94C3 FOREIGN KEY (variant_id) REFERENCES [IBSM-MOLGEN-DB].dbo.variants(id)
);


-- [IBSM-MOLGEN-DB].dbo.copy_number_variations definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.copy_number_variations;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.copy_number_variations (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	variant_id uniqueidentifier NOT NULL,
	start_position int NOT NULL,
	end_position int NOT NULL,
	chromosome varchar(2) COLLATE Latin1_General_CI_AS NOT NULL,
	[length] int NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__copy_num__3213E83FD38F295D PRIMARY KEY (id),
	CONSTRAINT uq_copy_number_variations UNIQUE (start_position,end_position,chromosome,[length]),
	CONSTRAINT FK__copy_numb__varia__61FB72FB FOREIGN KEY (variant_id) REFERENCES [IBSM-MOLGEN-DB].dbo.variants(id)
);
ALTER TABLE [IBSM-MOLGEN-DB].dbo.copy_number_variations WITH NOCHECK ADD CONSTRAINT CK__copy_numb__chrom__62EF9734 CHECK (([chromosome]='Y' OR [chromosome]='X' OR [chromosome]='22' OR [chromosome]='21' OR [chromosome]='20' OR [chromosome]='19' OR [chromosome]='18' OR [chromosome]='17' OR [chromosome]='16' OR [chromosome]='15' OR [chromosome]='14' OR [chromosome]='13' OR [chromosome]='12' OR [chromosome]='11' OR [chromosome]='10' OR [chromosome]='9' OR [chromosome]='8' OR [chromosome]='7' OR [chromosome]='6' OR [chromosome]='5' OR [chromosome]='4' OR [chromosome]='3' OR [chromosome]='2' OR [chromosome]='1'));


-- [IBSM-MOLGEN-DB].dbo.files definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.files;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.files (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	host varchar(128) COLLATE Latin1_General_CI_AS NOT NULL,
	[path] varchar(512) COLLATE Latin1_General_CI_AS NOT NULL,
	created_by uniqueidentifier NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__files__3213E83F868309F5 PRIMARY KEY (id),
	CONSTRAINT uq_host_path UNIQUE (host,[path]),
	CONSTRAINT FK__files__created_b__6F8A7843 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id)
);


-- [IBSM-MOLGEN-DB].dbo.fusions definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.fusions;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.fusions (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	variant_id uniqueidentifier NOT NULL,
	site_1_chromosome varchar(2) COLLATE Latin1_General_CI_AS NOT NULL,
	site_1_breakpoint int NOT NULL,
	site_1_strand varchar(1) COLLATE Latin1_General_CI_AS NOT NULL,
	site_2_chromosome varchar(2) COLLATE Latin1_General_CI_AS NOT NULL,
	site_2_breakpoint int NOT NULL,
	site_2_strand varchar(1) COLLATE Latin1_General_CI_AS NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__fusions__3213E83FB75B832F PRIMARY KEY (id),
	CONSTRAINT uq_fusions UNIQUE (site_1_chromosome,site_1_breakpoint,site_1_strand,site_2_chromosome,site_2_breakpoint,site_2_strand),
	CONSTRAINT FK__fusions__variant__577DE488 FOREIGN KEY (variant_id) REFERENCES [IBSM-MOLGEN-DB].dbo.variants(id)
);
ALTER TABLE [IBSM-MOLGEN-DB].dbo.fusions WITH NOCHECK ADD CONSTRAINT CK__fusions__site_1___587208C1 CHECK (([site_1_chromosome]='Y' OR [site_1_chromosome]='X' OR [site_1_chromosome]='22' OR [site_1_chromosome]='21' OR [site_1_chromosome]='20' OR [site_1_chromosome]='19' OR [site_1_chromosome]='18' OR [site_1_chromosome]='17' OR [site_1_chromosome]='16' OR [site_1_chromosome]='15' OR [site_1_chromosome]='14' OR [site_1_chromosome]='13' OR [site_1_chromosome]='12' OR [site_1_chromosome]='11' OR [site_1_chromosome]='10' OR [site_1_chromosome]='9' OR [site_1_chromosome]='8' OR [site_1_chromosome]='7' OR [site_1_chromosome]='6' OR [site_1_chromosome]='5' OR [site_1_chromosome]='4' OR [site_1_chromosome]='3' OR [site_1_chromosome]='2' OR [site_1_chromosome]='1'));
ALTER TABLE [IBSM-MOLGEN-DB].dbo.fusions WITH NOCHECK ADD CONSTRAINT CK__fusions__site_1___59662CFA CHECK (([site_1_strand]='.' OR [site_1_strand]='-' OR [site_1_strand]='+'));
ALTER TABLE [IBSM-MOLGEN-DB].dbo.fusions WITH NOCHECK ADD CONSTRAINT CK__fusions__site_2___5A5A5133 CHECK (([site_2_chromosome]='Y' OR [site_2_chromosome]='X' OR [site_2_chromosome]='22' OR [site_2_chromosome]='21' OR [site_2_chromosome]='20' OR [site_2_chromosome]='19' OR [site_2_chromosome]='18' OR [site_2_chromosome]='17' OR [site_2_chromosome]='16' OR [site_2_chromosome]='15' OR [site_2_chromosome]='14' OR [site_2_chromosome]='13' OR [site_2_chromosome]='12' OR [site_2_chromosome]='11' OR [site_2_chromosome]='10' OR [site_2_chromosome]='9' OR [site_2_chromosome]='8' OR [site_2_chromosome]='7' OR [site_2_chromosome]='6' OR [site_2_chromosome]='5' OR [site_2_chromosome]='4' OR [site_2_chromosome]='3' OR [site_2_chromosome]='2' OR [site_2_chromosome]='1'));
ALTER TABLE [IBSM-MOLGEN-DB].dbo.fusions WITH NOCHECK ADD CONSTRAINT CK__fusions__site_2___5B4E756C CHECK (([site_2_strand]='.' OR [site_2_strand]='-' OR [site_2_strand]='+'));


-- [IBSM-MOLGEN-DB].dbo.pipelines definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.pipelines;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.pipelines (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	pipeline_name varchar(256) COLLATE Latin1_General_CI_AS NOT NULL,
	pipeline_version varchar(32) COLLATE Latin1_General_CI_AS NOT NULL,
	pipeline_metadata nvarchar(MAX) COLLATE Latin1_General_CI_AS NOT NULL,
	created_by uniqueidentifier NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__pipeline__3213E83F04F4DE1E PRIMARY KEY (id),
	CONSTRAINT uq_pipeline_name_version UNIQUE (pipeline_name,pipeline_version),
	CONSTRAINT FK__pipelines__creat__763775D2 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id)
);


-- [IBSM-MOLGEN-DB].dbo.reference_genomes definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.reference_genomes;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.reference_genomes (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	reference_genome_name varchar(128) COLLATE Latin1_General_CI_AS NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	created_by uniqueidentifier NOT NULL,
	CONSTRAINT PK__referenc__3213E83FE0B6FAA3 PRIMARY KEY (id),
	CONSTRAINT uq_reference_genomes UNIQUE (reference_genome_name),
	CONSTRAINT FK__reference__creat__7CE47361 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id)
);


-- [IBSM-MOLGEN-DB].dbo.samples definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.samples;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.samples (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	patient_id uniqueidentifier NOT NULL,
	tissue_type varchar(64) COLLATE Latin1_General_CI_AS NOT NULL,
	tumor_cell_content float NOT NULL,
	sample_id varchar(128) COLLATE Latin1_General_CI_AS NOT NULL,
	sample_type varchar(64) COLLATE Latin1_General_CI_AS NOT NULL,
	created_by uniqueidentifier NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__samples__3213E83FB276B553 PRIMARY KEY (id),
	CONSTRAINT uq_sample_id UNIQUE (sample_id),
	CONSTRAINT FK__samples__created__3EB236BE FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__samples__patient__3DBE1285 FOREIGN KEY (patient_id) REFERENCES [IBSM-MOLGEN-DB].dbo.patients(id) ON DELETE CASCADE
);


-- [IBSM-MOLGEN-DB].dbo.sequences definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.sequences;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.sequences (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	sample_id uniqueidentifier NOT NULL,
	file_id uniqueidentifier NOT NULL,
	sequence_name varchar(128) COLLATE Latin1_General_CI_AS NOT NULL,
	sequence_metadata nvarchar(MAX) COLLATE Latin1_General_CI_AS NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_by uniqueidentifier NOT NULL,
	CONSTRAINT PK__sequence__3213E83FF1DA69ED PRIMARY KEY (id),
	CONSTRAINT UQ__sequence__07D884C78B448A4E UNIQUE (file_id),
	CONSTRAINT uq_seq_name UNIQUE (sequence_name),
	CONSTRAINT FK__sequences__creat__1B33F057 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__sequences__file___1A3FCC1E FOREIGN KEY (file_id) REFERENCES [IBSM-MOLGEN-DB].dbo.files(id),
	CONSTRAINT FK__sequences__sampl__194BA7E5 FOREIGN KEY (sample_id) REFERENCES [IBSM-MOLGEN-DB].dbo.samples(id) ON DELETE CASCADE
);


-- [IBSM-MOLGEN-DB].dbo.simple_variants definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.simple_variants;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.simple_variants (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	variant_id uniqueidentifier NOT NULL,
	reference_allele varchar(MAX) COLLATE Latin1_General_CI_AS NOT NULL,
	alt_allele varchar(MAX) COLLATE Latin1_General_CI_AS NOT NULL,
	variant_type varchar(10) COLLATE Latin1_General_CI_AS NOT NULL,
	reference_allele_hash binary(32) NOT NULL,
	alt_allele_hash binary(32) NOT NULL,
	chromosome varchar(2) COLLATE Latin1_General_CI_AS NOT NULL,
	start_position int NOT NULL,
	end_position int NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__simple_v__3213E83F7FE59458 PRIMARY KEY (id),
	CONSTRAINT uq_simple_variants UNIQUE (variant_type,reference_allele_hash,alt_allele_hash,chromosome,start_position,end_position),
	CONSTRAINT FK__simple_va__varia__4EE89E87 FOREIGN KEY (variant_id) REFERENCES [IBSM-MOLGEN-DB].dbo.variants(id)
);
ALTER TABLE [IBSM-MOLGEN-DB].dbo.simple_variants WITH NOCHECK ADD CONSTRAINT CK__simple_va__varia__4FDCC2C0 CHECK (([variant_type]='loh' OR [variant_type]='tumor only' OR [variant_type]='germline' OR [variant_type]='somatic'));
ALTER TABLE [IBSM-MOLGEN-DB].dbo.simple_variants WITH NOCHECK ADD CONSTRAINT CK__simple_va__chrom__50D0E6F9 CHECK (([chromosome]='Y' OR [chromosome]='X' OR [chromosome]='22' OR [chromosome]='21' OR [chromosome]='20' OR [chromosome]='19' OR [chromosome]='18' OR [chromosome]='17' OR [chromosome]='16' OR [chromosome]='15' OR [chromosome]='14' OR [chromosome]='13' OR [chromosome]='12' OR [chromosome]='11' OR [chromosome]='10' OR [chromosome]='9' OR [chromosome]='8' OR [chromosome]='7' OR [chromosome]='6' OR [chromosome]='5' OR [chromosome]='4' OR [chromosome]='3' OR [chromosome]='2' OR [chromosome]='1'));


-- [IBSM-MOLGEN-DB].dbo.tools definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.tools;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.tools (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	tool_name varchar(256) COLLATE Latin1_General_CI_AS NOT NULL,
	tool_version varchar(32) COLLATE Latin1_General_CI_AS NOT NULL,
	tool_metadata nvarchar(MAX) COLLATE Latin1_General_CI_AS NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	created_by uniqueidentifier NOT NULL,
	CONSTRAINT PK__tools__3213E83FD5815A56 PRIMARY KEY (id),
	CONSTRAINT uq_annotation_tool UNIQUE (tool_name,tool_version),
	CONSTRAINT FK__tools__created_b__039170F0 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id)
);


-- [IBSM-MOLGEN-DB].dbo.analyses definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.analyses;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.analyses (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	reference_genome_id uniqueidentifier NOT NULL,
	pipeline_id uniqueidentifier NOT NULL,
	file_id uniqueidentifier NOT NULL,
	date_of_report datetime NOT NULL,
	start_of_analysis datetime NOT NULL,
	qc nvarchar(MAX) COLLATE Latin1_General_CI_AS NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	created_by uniqueidentifier NOT NULL,
	CONSTRAINT PK__analyses__3213E83F43F6CF92 PRIMARY KEY (id),
	CONSTRAINT UQ__analyses__07D884C7A2E0B002 UNIQUE (file_id),
	CONSTRAINT FK__analyses__create__483BA0F8 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__analyses__file_i__47477CBF FOREIGN KEY (file_id) REFERENCES [IBSM-MOLGEN-DB].dbo.files(id),
	CONSTRAINT FK__analyses__pipeli__46535886 FOREIGN KEY (pipeline_id) REFERENCES [IBSM-MOLGEN-DB].dbo.pipelines(id),
	CONSTRAINT FK__analyses__refere__455F344D FOREIGN KEY (reference_genome_id) REFERENCES [IBSM-MOLGEN-DB].dbo.reference_genomes(id)
);


-- [IBSM-MOLGEN-DB].dbo.analysis_specific_variants definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.analysis_specific_variants;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.analysis_specific_variants (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	variant_id uniqueidentifier NOT NULL,
	tool_id uniqueidentifier NOT NULL,
	analysis_id uniqueidentifier NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	created_by uniqueidentifier NOT NULL,
	CONSTRAINT PK__analysis__3213E83F9DD7FC95 PRIMARY KEY (id),
	CONSTRAINT uq_analysis_specific_variants UNIQUE (variant_id,tool_id,analysis_id),
	CONSTRAINT FK__analysis___analy__23C93658 FOREIGN KEY (analysis_id) REFERENCES [IBSM-MOLGEN-DB].dbo.analyses(id),
	CONSTRAINT FK__analysis___creat__24BD5A91 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__analysis___tool___22D5121F FOREIGN KEY (tool_id) REFERENCES [IBSM-MOLGEN-DB].dbo.tools(id),
	CONSTRAINT FK__analysis___varia__21E0EDE6 FOREIGN KEY (variant_id) REFERENCES [IBSM-MOLGEN-DB].dbo.variants(id)
);


-- [IBSM-MOLGEN-DB].dbo.annotation_maps definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.annotation_maps;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.annotation_maps (
	annotation_id uniqueidentifier NOT NULL,
	analysis_specific_variant_id uniqueidentifier NOT NULL,
	CONSTRAINT PK__annotati__E51FF2E95C54570E PRIMARY KEY (annotation_id,analysis_specific_variant_id),
	CONSTRAINT FK__annotatio__analy__35E7E693 FOREIGN KEY (analysis_specific_variant_id) REFERENCES [IBSM-MOLGEN-DB].dbo.analysis_specific_variants(id),
	CONSTRAINT FK__annotatio__annot__34F3C25A FOREIGN KEY (annotation_id) REFERENCES [IBSM-MOLGEN-DB].dbo.annotations(id)
);


-- [IBSM-MOLGEN-DB].dbo.pipe_tool_maps definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.pipe_tool_maps;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.pipe_tool_maps (
	pipeline_id uniqueidentifier NOT NULL,
	tool_id uniqueidentifier NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__pipe_too__1D915E57B7FCB979 PRIMARY KEY (pipeline_id,tool_id),
	CONSTRAINT FK__pipe_tool__creat__2E7BCEF5 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__pipe_tool__pipel__2C938683 FOREIGN KEY (pipeline_id) REFERENCES [IBSM-MOLGEN-DB].dbo.pipelines(id),
	CONSTRAINT FK__pipe_tool__tool___2D87AABC FOREIGN KEY (tool_id) REFERENCES [IBSM-MOLGEN-DB].dbo.tools(id)
);


-- [IBSM-MOLGEN-DB].dbo.seq_ana_maps definition

-- Drop table

DROP TABLE [IBSM-MOLGEN-DB].dbo.seq_ana_maps;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.seq_ana_maps (
	analysis_id uniqueidentifier NOT NULL,
	sequence_id uniqueidentifier NOT NULL,
	CONSTRAINT PK__seq_ana___003297E8903D9610 PRIMARY KEY (analysis_id,sequence_id),
	CONSTRAINT FK__seq_ana_m__analy__31233176 FOREIGN KEY (analysis_id) REFERENCES [IBSM-MOLGEN-DB].dbo.analyses(id) ON DELETE CASCADE,
	CONSTRAINT FK__seq_ana_m__seque__321755AF FOREIGN KEY (sequence_id) REFERENCES [IBSM-MOLGEN-DB].dbo.sequences(id) ON DELETE CASCADE
);
