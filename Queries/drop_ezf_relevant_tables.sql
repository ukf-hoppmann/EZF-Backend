DELETE FROM number_values;
DELETE FROM boolean_values;
DELETE FROM datetime_values;
DELETE FROM enum_values;
DELETE FROM text_values;
DELETE FROM field_option_values;
DELETE FROM form_field_options;
DELETE FROM field_options;
DELETE FROM form_form_values;
DELETE FROM form_form_fields;
DELETE FROM form_values;
DELETE FROM process_values;
DELETE FROM enum_options;
DELETE FROM form_fields;
DELETE FROM fields;
DELETE FROM process_forms;
DELETE FROM forms;
DELETE FROM processes;

EXEC DropAllConstraintsForEZF 'number_values';
EXEC DropAllConstraintsForEZF 'boolean_values';
EXEC DropAllConstraintsForEZF 'datetime_values';
EXEC DropAllConstraintsForEZF 'enum_values';
EXEC DropAllConstraintsForEZF 'text_values';
EXEC DropAllConstraintsForEZF 'form_values';
EXEC DropAllConstraintsForEZF 'process_values';
EXEC DropAllConstraintsForEZF 'enum_options';
EXEC DropAllConstraintsForEZF 'form_fields';
EXEC DropAllConstraintsForEZF 'fields';
EXEC DropAllConstraintsForEZF 'process_forms';
EXEC DropAllConstraintsForEZF 'forms';
EXEC DropAllConstraintsForEZF 'processes';

DROP TABLE [IBSM-MOLGEN-DB].dbo.fields;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.fields (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	field_name varchar(256) COLLATE SQL_Latin1_General_CP1_CI_AS NOT NULL,
	field_abbreviation varchar(256) COLLATE SQL_Latin1_General_CP1_CI_AS NOT NULL,
	field_label varchar(256) COLLATE SQL_Latin1_General_CP1_CI_AS NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	field_type varchar(256) COLLATE SQL_Latin1_General_CP1_CI_AS NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__fields__3213E83F8EF29958 PRIMARY KEY (id),
	CONSTRAINT UQ__fields__7EFADAB9A3ECE7A0 UNIQUE (field_name),
	CONSTRAINT UQ__fields__8089D829136E307D UNIQUE (field_abbreviation),
	CONSTRAINT FK__fields__created___7B5B524B FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id)
);

DROP TABLE [IBSM-MOLGEN-DB].dbo.forms;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.forms (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	form_name varchar(256) COLLATE SQL_Latin1_General_CP1_CI_AS NOT NULL,
	form_label varchar(256) COLLATE SQL_Latin1_General_CP1_CI_AS NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__forms__3213E83FEF7DB222 PRIMARY KEY (id),
	CONSTRAINT UQ__forms__7790D912F7B9C51D UNIQUE (form_name),
	CONSTRAINT FK__forms__created_b__72C60C4A FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.processes;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.processes (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	process_name varchar(256) COLLATE SQL_Latin1_General_CP1_CI_AS NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__processe__3213E83FB88FE2CA PRIMARY KEY (id),
	CONSTRAINT UQ__processe__A18241BC9DF3E381 UNIQUE (process_name),
	CONSTRAINT FK__processes__creat__02FC7413 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.enum_options;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.enum_options (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	field_id uniqueidentifier NOT NULL,
	enum_option varchar(256) COLLATE SQL_Latin1_General_CP1_CI_AS NOT NULL,
	enum_position int DEFAULT 0 NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__enum_opt__3213E83F06BB5BAB PRIMARY KEY (id),
	CONSTRAINT uq_enum_optopm UNIQUE (field_id,enum_option),
	CONSTRAINT FK__enum_opti__creat__57DD0BE4 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__enum_opti__field__56E8E7AB FOREIGN KEY (field_id) REFERENCES [IBSM-MOLGEN-DB].dbo.fields(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.form_fields;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.form_fields (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	form_id uniqueidentifier NOT NULL,
	field_id uniqueidentifier NOT NULL,
	field_mandatory bit DEFAULT 1 NOT NULL,
	field_position int DEFAULT 0 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__form_fie__3213E83F3347C74C PRIMARY KEY (id),
	CONSTRAINT FK__form_fiel__creat__4E53A1AA FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__form_fiel__field__4D5F7D71 FOREIGN KEY (field_id) REFERENCES [IBSM-MOLGEN-DB].dbo.fields(id),
	CONSTRAINT FK__form_fiel__form___4C6B5938 FOREIGN KEY (form_id) REFERENCES [IBSM-MOLGEN-DB].dbo.forms(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.process_forms;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.process_forms (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	process_id uniqueidentifier NOT NULL,
	form_id uniqueidentifier NOT NULL,
	form_position int DEFAULT 0 NOT NULL,
	[checkpoint] bit DEFAULT 0 NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__process___3213E83FC1D1540E PRIMARY KEY (id),
	CONSTRAINT uq_process_form UNIQUE (process_id,form_id,form_position),
	CONSTRAINT FK__process_f__creat__6CD828CA FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__process_f__form___6BE40491 FOREIGN KEY (form_id) REFERENCES [IBSM-MOLGEN-DB].dbo.forms(id),
	CONSTRAINT FK__process_f__proce__6AEFE058 FOREIGN KEY (process_id) REFERENCES [IBSM-MOLGEN-DB].dbo.processes(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.process_values;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.process_values (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	patient_id uniqueidentifier NOT NULL,
	process_id uniqueidentifier NOT NULL,
	current_step int DEFAULT 0 NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__process___3213E83F6DDC2BB8 PRIMARY KEY (id),
	CONSTRAINT FK__process_v__creat__6166761E FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__process_v__patie__5F7E2DAC FOREIGN KEY (patient_id) REFERENCES [IBSM-MOLGEN-DB].dbo.patients(id) ON DELETE CASCADE,
	CONSTRAINT FK__process_v__proce__607251E5 FOREIGN KEY (process_id) REFERENCES [IBSM-MOLGEN-DB].dbo.processes(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.form_values;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.form_values (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	patient_id uniqueidentifier NOT NULL,
	form_id uniqueidentifier NOT NULL,
	process_value_id uniqueidentifier NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__form_val__3213E83F0B4BB123 PRIMARY KEY (id),
	CONSTRAINT FK__form_valu__creat__09746778 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__form_valu__form___078C1F06 FOREIGN KEY (form_id) REFERENCES [IBSM-MOLGEN-DB].dbo.forms(id),
	CONSTRAINT FK__form_valu__patie__0697FACD FOREIGN KEY (patient_id) REFERENCES [IBSM-MOLGEN-DB].dbo.patients(id) ON DELETE CASCADE,
	CONSTRAINT FK__form_valu__proce__0880433F FOREIGN KEY (process_value_id) REFERENCES [IBSM-MOLGEN-DB].dbo.process_values(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.number_values;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.number_values (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	form_value_id uniqueidentifier NOT NULL,
	field_id uniqueidentifier NOT NULL,
	value float NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__number_v__3213E83F3C678989 PRIMARY KEY (id),
	CONSTRAINT FK__number_va__creat__19AACF41 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__number_va__field__18B6AB08 FOREIGN KEY (field_id) REFERENCES [IBSM-MOLGEN-DB].dbo.fields(id),
	CONSTRAINT FK__number_va__form___17C286CF FOREIGN KEY (form_value_id) REFERENCES [IBSM-MOLGEN-DB].dbo.form_values(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.text_values;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.text_values (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	form_value_id uniqueidentifier NOT NULL,
	field_id uniqueidentifier NOT NULL,
	value varchar(MAX) COLLATE SQL_Latin1_General_CP1_CI_AS NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__text_val__3213E83F3537E813 PRIMARY KEY (id),
	CONSTRAINT FK__text_valu__creat__22401542 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__text_valu__field__214BF109 FOREIGN KEY (field_id) REFERENCES [IBSM-MOLGEN-DB].dbo.fields(id),
	CONSTRAINT FK__text_valu__form___2057CCD0 FOREIGN KEY (form_value_id) REFERENCES [IBSM-MOLGEN-DB].dbo.form_values(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.boolean_values;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.boolean_values (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	form_value_id uniqueidentifier NOT NULL,
	field_id uniqueidentifier NOT NULL,
	value bit NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__boolean___3213E83FA00DC2C4 PRIMARY KEY (id),
	CONSTRAINT FK__boolean_v__creat__336AA144 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__boolean_v__field__32767D0B FOREIGN KEY (field_id) REFERENCES [IBSM-MOLGEN-DB].dbo.fields(id),
	CONSTRAINT FK__boolean_v__form___318258D2 FOREIGN KEY (form_value_id) REFERENCES [IBSM-MOLGEN-DB].dbo.form_values(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.datetime_values;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.datetime_values (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	form_value_id uniqueidentifier NOT NULL,
	field_id uniqueidentifier NOT NULL,
	[start] datetime NOT NULL,
	[end] datetime NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__datetime__3213E83F953F9C25 PRIMARY KEY (id),
	CONSTRAINT FK__datetime___creat__2AD55B43 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__datetime___field__29E1370A FOREIGN KEY (field_id) REFERENCES [IBSM-MOLGEN-DB].dbo.fields(id),
	CONSTRAINT FK__datetime___form___28ED12D1 FOREIGN KEY (form_value_id) REFERENCES [IBSM-MOLGEN-DB].dbo.form_values(id)
);


DROP TABLE [IBSM-MOLGEN-DB].dbo.enum_values;

CREATE TABLE [IBSM-MOLGEN-DB].dbo.enum_values (
	id uniqueidentifier DEFAULT newid() NOT NULL,
	form_value_id uniqueidentifier NOT NULL,
	enum_id uniqueidentifier NOT NULL,
	active bit DEFAULT 1 NOT NULL,
	created_by uniqueidentifier NOT NULL,
	created_at datetime DEFAULT getdate() NOT NULL,
	changed_at datetime DEFAULT getdate() NOT NULL,
	CONSTRAINT PK__enum_val__3213E83F48359818 PRIMARY KEY (id),
	CONSTRAINT FK__enum_valu__creat__3BFFE745 FOREIGN KEY (created_by) REFERENCES [IBSM-MOLGEN-DB].dbo.users(id),
	CONSTRAINT FK__enum_valu__enum___3B0BC30C FOREIGN KEY (enum_id) REFERENCES [IBSM-MOLGEN-DB].dbo.enum_options(id),
	CONSTRAINT FK__enum_valu__form___3A179ED3 FOREIGN KEY (form_value_id) REFERENCES [IBSM-MOLGEN-DB].dbo.form_values(id)
);