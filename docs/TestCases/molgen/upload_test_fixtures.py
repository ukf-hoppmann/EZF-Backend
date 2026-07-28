#!/usr/bin/env python3
"""Load repeatable MolgenDB JSON fixtures directly into local SQL Server.

The loader has no dependency on the MolgenDB REST API or its Python package. It
validates every selected fixture before streaming one atomic, idempotent SQL
script into the configured database container.
"""

from __future__ import annotations

import argparse
from datetime import date, datetime
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
from typing import Any


DEFAULT_DB_CONTAINER = "ezf-dev-db-1"
DEFAULT_DATABASE = "molgendb"
DEFAULT_EDGE_CASE_FILE = Path(__file__).with_name("05_edge_cases.sql")
FIXTURE_USER_ID = "f17e57f1-7f75-4af7-bf8b-e9bd15ec6072"
FIXTURE_USERNAME = "ezf-test-fixture-loader"
MAX_ERROR_BODY_LENGTH = 4_000

CHROMOSOMES = {str(number) for number in range(1, 23)} | {"X", "Y"}
IDENTIFIER_TYPES = {"mtb", "master", "patho"}
SEX_VALUES = {"f", "m", "u"}
STRANDS = {"+", "-", "."}
VARIANT_TYPES = {"somatic", "germline", "tumor only", "loh"}


class FixtureUploadError(RuntimeError):
    """Report an expected fixture validation or database execution failure."""


def discover_fixture_paths(
    fixture_file: Path | None,
    fixture_directory: Path | None,
) -> list[Path]:
    """Return selected JSON fixtures in deterministic filename order."""
    if (fixture_file is None) == (fixture_directory is None):
        raise FixtureUploadError(
            "Select exactly one source with --file or --directory."
        )

    if fixture_file is not None:
        if not fixture_file.is_file():
            raise FixtureUploadError(f"Fixture file not found: {fixture_file}")
        if fixture_file.suffix.lower() != ".json":
            raise FixtureUploadError(f"Fixture must be a JSON file: {fixture_file}")
        return [fixture_file]

    if fixture_directory is None or not fixture_directory.is_dir():
        raise FixtureUploadError(
            f"Fixture directory not found: {fixture_directory}"
        )

    fixtures = sorted(
        (
            path
            for path in fixture_directory.iterdir()
            if path.is_file() and path.suffix.lower() == ".json"
        ),
        key=lambda path: path.name,
    )
    if not fixtures:
        raise FixtureUploadError(
            f"No JSON fixture files found in: {fixture_directory}"
        )
    return fixtures


def load_fixture(path: Path) -> dict[str, Any]:
    """Read and validate one fixture document."""
    try:
        document = json.loads(path.read_text(encoding="utf-8"))
    except OSError as exc:
        raise FixtureUploadError(f"Could not read {path}: {exc}") from exc
    except json.JSONDecodeError as exc:
        raise FixtureUploadError(
            f"Invalid JSON in {path} at line {exc.lineno}, column {exc.colno}: "
            f"{exc.msg}"
        ) from exc

    validate_fixture_document(document, path)
    return document


def _fail(path: Path, field: str, message: str) -> None:
    raise FixtureUploadError(f"{path}: {field}: {message}")


def _mapping(value: Any, path: Path, field: str) -> dict[str, Any]:
    if not isinstance(value, dict):
        _fail(path, field, "must be an object")
    return value


def _list(value: Any, path: Path, field: str) -> list[Any]:
    if not isinstance(value, list):
        _fail(path, field, "must be an array")
    return value


def _required(
    document: dict[str, Any],
    key: str,
    expected_type: type | tuple[type, ...],
    path: Path,
    field: str,
) -> Any:
    full_field = f"{field}.{key}" if field else key
    if key not in document:
        _fail(path, full_field, "is required")
    value = document[key]
    if expected_type is int:
        valid = type(value) is int
    elif expected_type in ((int, float), (float, int)):
        valid = type(value) in (int, float)
    else:
        valid = isinstance(value, expected_type)
    if not valid:
        _fail(path, full_field, f"must be {expected_type}")
    return value


def _non_empty_text(
    document: dict[str, Any],
    key: str,
    path: Path,
    field: str,
    *,
    max_length: int,
) -> str:
    value = _required(document, key, str, path, field)
    full_field = f"{field}.{key}" if field else key
    if not value:
        _fail(path, full_field, "must not be empty")
    if len(value) > max_length:
        _fail(path, full_field, f"must contain at most {max_length} characters")
    return value


def _enum(
    document: dict[str, Any],
    key: str,
    allowed: set[str],
    path: Path,
    field: str,
) -> str:
    value = _required(document, key, str, path, field)
    if value not in allowed:
        full_field = f"{field}.{key}" if field else key
        _fail(path, full_field, f"must be one of {sorted(allowed)}")
    return value


def _finite_number(
    document: dict[str, Any],
    key: str,
    path: Path,
    field: str,
) -> int | float:
    value = _required(document, key, (int, float), path, field)
    if not math.isfinite(value):
        full_field = f"{field}.{key}" if field else key
        _fail(path, full_field, "must be finite")
    return value


def _validate_file(document: Any, path: Path, field: str) -> None:
    file_document = _mapping(document, path, field)
    _non_empty_text(file_document, "host", path, field, max_length=128)
    _non_empty_text(file_document, "path", path, field, max_length=512)


def _validate_sample(document: Any, path: Path, field: str) -> None:
    sample = _mapping(document, path, field)
    _non_empty_text(sample, "tissue_type", path, field, max_length=64)
    tumor_content = _finite_number(sample, "tumor_cell_content", path, field)
    if not -1 <= tumor_content <= 1:
        _fail(path, f"{field}.tumor_cell_content", "must be between -1 and 1")
    _non_empty_text(sample, "sample_id", path, field, max_length=128)
    _non_empty_text(sample, "sample_type", path, field, max_length=64)


def _validate_annotations(document: Any, path: Path, field: str) -> None:
    annotations = _mapping(document, path, field)
    for name, value in annotations.items():
        if not isinstance(name, str) or not name or len(name) > 256:
            _fail(path, field, "annotation names must contain 1 to 256 characters")
        try:
            converted = annotation_value_to_text(value)
        except FixtureUploadError as exc:
            _fail(path, f"{field}.{name}", str(exc))
        if len(converted) > 1024:
            _fail(path, f"{field}.{name}", "converted value exceeds 1024 characters")


def _validate_simple_variant(document: Any, path: Path, field: str) -> None:
    variant = _mapping(document, path, field)
    _non_empty_text(variant, "reference_allele", path, field, max_length=100_000)
    _non_empty_text(variant, "alt_allele", path, field, max_length=100_000)
    _enum(variant, "chromosome", CHROMOSOMES, path, field)
    start = _required(variant, "start_position", int, path, field)
    end = _required(variant, "end_position", int, path, field)
    if start < 0 or end < start:
        _fail(path, field, "positions must satisfy 0 <= start_position <= end_position")
    _enum(variant, "variant_type", VARIANT_TYPES, path, field)
    _validate_annotations(
        _required(variant, "annotations", dict, path, field),
        path,
        f"{field}.annotations",
    )


def _validate_fusion(document: Any, path: Path, field: str) -> None:
    fusion = _mapping(document, path, field)
    _enum(fusion, "site_1_chromosome", CHROMOSOMES, path, field)
    _required(fusion, "site_1_breakpoint", int, path, field)
    _enum(fusion, "site_1_strand", STRANDS, path, field)
    _enum(fusion, "site_2_chromosome", CHROMOSOMES, path, field)
    _required(fusion, "site_2_breakpoint", int, path, field)
    _enum(fusion, "site_2_strand", STRANDS, path, field)


def _validate_cnv(document: Any, path: Path, field: str) -> None:
    cnv = _mapping(document, path, field)
    _enum(cnv, "chr", CHROMOSOMES, path, field)
    start = _required(cnv, "start", int, path, field)
    end = _required(cnv, "end", int, path, field)
    if start < 0 or end < start:
        _fail(path, field, "positions must satisfy 0 <= start <= end")
    _validate_annotations(
        _required(cnv, "annotations", dict, path, field),
        path,
        f"{field}.annotations",
    )


def _validate_biomarker(document: Any, path: Path, field: str) -> None:
    biomarker = _mapping(document, path, field)
    _non_empty_text(biomarker, "name", path, field, max_length=256)
    _finite_number(biomarker, "value", path, field)
    _finite_number(biomarker, "ci_lb", path, field)
    _finite_number(biomarker, "ci_ub", path, field)


def _validate_caller(document: Any, path: Path, field: str) -> None:
    caller = _mapping(document, path, field)
    _non_empty_text(caller, "tool_name", path, field, max_length=256)
    _non_empty_text(caller, "tool_version", path, field, max_length=32)
    _required(caller, "tool_metadata", dict, path, field)

    collections = (
        ("simple_variants", _validate_simple_variant),
        ("fusions", _validate_fusion),
        ("copy_number_variations", _validate_cnv),
        ("biomarkers", _validate_biomarker),
    )
    for key, validator in collections:
        values = caller.get(key)
        if values is None:
            continue
        for index, value in enumerate(_list(values, path, f"{field}.{key}")):
            validator(value, path, f"{field}.{key}[{index}]")


def validate_fixture_document(document: Any, path: Path) -> None:
    """Validate the supported MolgenDB fixture contract without external packages."""
    patient = _mapping(document, path, "")
    _non_empty_text(patient, "first_name", path, "", max_length=256)
    _non_empty_text(patient, "last_name", path, "", max_length=256)
    piz = _non_empty_text(patient, "piz", path, "", max_length=8)
    if len(piz) != 8:
        _fail(path, "piz", "must contain exactly 8 characters")
    _enum(patient, "sex", SEX_VALUES, path, "")

    date_of_birth = _required(patient, "date_of_birth", str, path, "")
    try:
        date.fromisoformat(date_of_birth)
    except ValueError:
        _fail(path, "date_of_birth", "must be an ISO date")

    identifiers = _required(patient, "identifiers", list, path, "")
    for index, identifier_value in enumerate(identifiers):
        field = f"identifiers[{index}]"
        identifier = _mapping(identifier_value, path, field)
        _enum(identifier, "type", IDENTIFIER_TYPES, path, field)
        _non_empty_text(identifier, "value", path, field, max_length=128)

    analysis = _mapping(
        _required(patient, "analysis", dict, path, ""),
        path,
        "analysis",
    )
    _validate_file(
        _required(analysis, "file", dict, path, "analysis"),
        path,
        "analysis.file",
    )
    for key in ("date_of_report", "start_of_analysis"):
        value = _required(analysis, key, str, path, "analysis")
        try:
            datetime.fromisoformat(value.replace("Z", "+00:00"))
        except ValueError:
            _fail(path, f"analysis.{key}", "must be an ISO date-time")
    _non_empty_text(
        analysis,
        "reference_genome",
        path,
        "analysis",
        max_length=128,
    )
    _required(analysis, "qc", dict, path, "analysis")

    sequences = _required(analysis, "sequences", list, path, "analysis")
    if not sequences:
        _fail(path, "analysis.sequences", "must contain at least one sequence")
    for index, sequence_value in enumerate(sequences):
        field = f"analysis.sequences[{index}]"
        sequence = _mapping(sequence_value, path, field)
        _validate_file(
            _required(sequence, "file", dict, path, field),
            path,
            f"{field}.file",
        )
        _non_empty_text(sequence, "seq_name", path, field, max_length=128)
        _required(sequence, "seq_metadata", dict, path, field)
        _validate_sample(
            _required(sequence, "sample", dict, path, field),
            path,
            f"{field}.sample",
        )

    pipeline = _mapping(
        _required(analysis, "pipeline", dict, path, "analysis"),
        path,
        "analysis.pipeline",
    )
    _non_empty_text(
        pipeline,
        "pipeline_name",
        path,
        "analysis.pipeline",
        max_length=256,
    )
    _non_empty_text(
        pipeline,
        "pipeline_version",
        path,
        "analysis.pipeline",
        max_length=32,
    )
    _required(pipeline, "pip_metadata", dict, path, "analysis.pipeline")

    callers = _required(analysis, "callers", list, path, "analysis")
    if not callers:
        _fail(path, "analysis.callers", "must contain at least one caller")
    for index, caller in enumerate(callers):
        _validate_caller(caller, path, f"analysis.callers[{index}]")


def annotation_value_to_text(value: Any) -> str:
    """Match the string representation used by the former upload service."""
    if isinstance(value, dict):
        raise FixtureUploadError("nested annotation objects are not supported")
    if isinstance(value, list):
        if any(isinstance(item, (dict, list)) for item in value):
            raise FixtureUploadError("nested annotation arrays are not supported")
        return ",".join(annotation_value_to_text(item) for item in value)
    if value is True:
        return "True"
    if value is False:
        return "False"
    if value is None:
        return "None"
    if isinstance(value, float) and not math.isfinite(value):
        raise FixtureUploadError("annotation numbers must be finite")
    return str(value)


def _sql_text(value: str) -> str:
    return "N'" + value.replace("'", "''") + "'"


def _sql_json(value: Any) -> str:
    return _sql_text(
        json.dumps(value, ensure_ascii=False, separators=(",", ":"))
    )


def _sql_number(value: int | float) -> str:
    return repr(value)


class SqlFixtureBuilder:
    """Build one idempotent transaction while retaining generated row identities."""

    def __init__(self) -> None:
        self.lines: list[str] = []
        self.counter = 0

    def variable(self, prefix: str) -> str:
        self.counter += 1
        return f"@{prefix}_{self.counter}"

    def add(self, *lines: str) -> None:
        self.lines.extend(lines)

    def ensure_file(self, document: dict[str, Any]) -> str:
        variable = self.variable("file")
        host = _sql_text(document["host"])
        file_path = _sql_text(document["path"])
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = id FROM files WHERE host = {host} AND path = {file_path};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            "    INSERT INTO files (id, host, path, created_by)",
            f"    VALUES ({variable}, {host}, {file_path}, @fixture_user_id);",
            "END;",
        )
        return variable

    def ensure_patient(self, document: dict[str, Any]) -> str:
        variable = self.variable("patient")
        piz = _sql_text(document["piz"])
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = id FROM patients WHERE primary_hospital_id = {piz};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            "    INSERT INTO patients (",
            "        id, first_name, last_name, primary_hospital_id,",
            "        date_of_birth, sex, created_by",
            "    )",
            "    VALUES (",
            f"        {variable}, {_sql_text(document['first_name'])},",
            f"        {_sql_text(document['last_name'])}, {piz},",
            f"        {_sql_text(document['date_of_birth'])},",
            f"        {_sql_text(document['sex'])}, @fixture_user_id",
            "    );",
            "END;",
        )
        for identifier in document["identifiers"]:
            identifier_type = _sql_text(identifier["type"])
            value = _sql_text(identifier["value"])
            self.add(
                "IF NOT EXISTS (",
                "    SELECT 1 FROM patient_identifiers",
                f"    WHERE type = {identifier_type} AND value = {value}",
                ")",
                "BEGIN",
                "    INSERT INTO patient_identifiers (patient_id, type, value, created_by)",
                f"    VALUES ({variable}, {identifier_type}, {value}, @fixture_user_id);",
                "END;",
            )
        return variable

    def ensure_sample(self, patient: str, document: dict[str, Any]) -> str:
        variable = self.variable("sample")
        sample_id = _sql_text(document["sample_id"])
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = id FROM samples WHERE sample_id = {sample_id};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            "    INSERT INTO samples (",
            "        id, patient_id, tissue_type, tumor_cell_content,",
            "        sample_id, sample_type, created_by",
            "    )",
            "    VALUES (",
            f"        {variable}, {patient}, {_sql_text(document['tissue_type'])},",
            f"        {_sql_number(document['tumor_cell_content'])}, {sample_id},",
            f"        {_sql_text(document['sample_type'])}, @fixture_user_id",
            "    );",
            "END;",
        )
        return variable

    def ensure_sequence(
        self,
        patient: str,
        document: dict[str, Any],
    ) -> str:
        sample = self.ensure_sample(patient, document["sample"])
        file_id = self.ensure_file(document["file"])
        variable = self.variable("sequence")
        name = _sql_text(document["seq_name"])
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = id FROM sequences WHERE sequence_name = {name};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            "    INSERT INTO sequences (",
            "        id, sample_id, file_id, sequence_name, sequence_metadata, created_by",
            "    )",
            "    VALUES (",
            f"        {variable}, {sample}, {file_id}, {name},",
            f"        {_sql_json(document['seq_metadata'])}, @fixture_user_id",
            "    );",
            "END;",
        )
        return variable

    def ensure_pipeline(self, document: dict[str, Any]) -> str:
        variable = self.variable("pipeline")
        name = _sql_text(document["pipeline_name"])
        version = _sql_text(document["pipeline_version"])
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = id FROM pipelines",
            f"WHERE pipeline_name = {name} AND pipeline_version = {version};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            "    INSERT INTO pipelines (",
            "        id, pipeline_name, pipeline_version, pipeline_metadata, created_by",
            "    )",
            f"    VALUES ({variable}, {name}, {version},",
            f"        {_sql_json(document['pip_metadata'])}, @fixture_user_id);",
            "END;",
        )
        return variable

    def ensure_reference_genome(self, name_value: str) -> str:
        variable = self.variable("reference")
        name = _sql_text(name_value)
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = id FROM reference_genomes",
            f"WHERE reference_genome_name = {name};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            "    INSERT INTO reference_genomes (id, reference_genome_name, created_by)",
            f"    VALUES ({variable}, {name}, @fixture_user_id);",
            "END;",
        )
        return variable

    def ensure_analysis(
        self,
        document: dict[str, Any],
        pipeline: str,
        reference_genome: str,
        sequences: list[str],
    ) -> str:
        file_id = self.ensure_file(document["file"])
        variable = self.variable("analysis")
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = id FROM analyses WHERE file_id = {file_id};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            "    INSERT INTO analyses (",
            "        id, reference_genome_id, pipeline_id, file_id, date_of_report,",
            "        start_of_analysis, qc, created_by",
            "    )",
            "    VALUES (",
            f"        {variable}, {reference_genome}, {pipeline}, {file_id},",
            f"        {_sql_text(document['date_of_report'])},",
            f"        {_sql_text(document['start_of_analysis'])},",
            f"        {_sql_json(document['qc'])}, @fixture_user_id",
            "    );",
            "END;",
        )
        for sequence in sequences:
            self.add(
                "IF NOT EXISTS (",
                "    SELECT 1 FROM seq_ana_maps",
                f"    WHERE analysis_id = {variable} AND sequence_id = {sequence}",
                ")",
                f"    INSERT INTO seq_ana_maps (analysis_id, sequence_id)",
                f"    VALUES ({variable}, {sequence});",
            )
        return variable

    def ensure_tool(self, pipeline: str, document: dict[str, Any]) -> str:
        variable = self.variable("tool")
        name = _sql_text(document["tool_name"])
        version = _sql_text(document["tool_version"])
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = id FROM tools",
            f"WHERE tool_name = {name} AND tool_version = {version};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            "    INSERT INTO tools (",
            "        id, tool_name, tool_version, tool_metadata, created_by",
            "    )",
            f"    VALUES ({variable}, {name}, {version},",
            f"        {_sql_json(document['tool_metadata'])}, @fixture_user_id);",
            "END;",
            "IF NOT EXISTS (",
            "    SELECT 1 FROM pipe_tool_maps",
            f"    WHERE pipeline_id = {pipeline} AND tool_id = {variable}",
            ")",
            "    INSERT INTO pipe_tool_maps (pipeline_id, tool_id, created_by)",
            f"    VALUES ({pipeline}, {variable}, @fixture_user_id);",
        )
        return variable

    def ensure_simple_variant(self, document: dict[str, Any]) -> str:
        variable = self.variable("variant")
        reference = _sql_text(document["reference_allele"])
        alternate = _sql_text(document["alt_allele"])
        variant_type = _sql_text(document["variant_type"])
        chromosome = _sql_text(document["chromosome"])
        start = document["start_position"]
        end = document["end_position"]
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = variant_id FROM simple_variants",
            f"WHERE variant_type = {variant_type}",
            f"  AND reference_allele = {reference} AND alt_allele = {alternate}",
            f"  AND chromosome = {chromosome}",
            f"  AND start_position = {start} AND end_position = {end};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            f"    INSERT INTO variants (id, created_by)",
            f"    VALUES ({variable}, @fixture_user_id);",
            "    INSERT INTO simple_variants (",
            "        id, variant_id, reference_allele, alt_allele, variant_type,",
            "        reference_allele_hash, alt_allele_hash, chromosome,",
            "        start_position, end_position",
            "    )",
            "    VALUES (",
            f"        NEWID(), {variable}, {reference}, {alternate}, {variant_type},",
            f"        HASHBYTES('MD5', CONVERT(varchar(max), {reference})),",
            f"        HASHBYTES('MD5', CONVERT(varchar(max), {alternate})),",
            f"        {chromosome}, {start}, {end}",
            "    );",
            "END;",
        )
        return variable

    def ensure_fusion(self, document: dict[str, Any]) -> str:
        variable = self.variable("variant")
        values = (
            _sql_text(document["site_1_chromosome"]),
            document["site_1_breakpoint"],
            _sql_text(document["site_1_strand"]),
            _sql_text(document["site_2_chromosome"]),
            document["site_2_breakpoint"],
            _sql_text(document["site_2_strand"]),
        )
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = variant_id FROM fusions",
            f"WHERE site_1_chromosome = {values[0]}",
            f"  AND site_1_breakpoint = {values[1]} AND site_1_strand = {values[2]}",
            f"  AND site_2_chromosome = {values[3]}",
            f"  AND site_2_breakpoint = {values[4]} AND site_2_strand = {values[5]};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            f"    INSERT INTO variants (id, created_by)",
            f"    VALUES ({variable}, @fixture_user_id);",
            "    INSERT INTO fusions (",
            "        id, variant_id, site_1_chromosome, site_1_breakpoint,",
            "        site_1_strand, site_2_chromosome, site_2_breakpoint, site_2_strand",
            "    )",
            f"    VALUES (NEWID(), {variable}, {', '.join(map(str, values))});",
            "END;",
        )
        return variable

    def ensure_cnv(self, document: dict[str, Any]) -> str:
        variable = self.variable("variant")
        chromosome = _sql_text(document["chr"])
        start = document["start"]
        end = document["end"]
        length = end - start
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = variant_id FROM copy_number_variations",
            f"WHERE start_position = {start} AND end_position = {end}",
            f"  AND chromosome = {chromosome} AND length = {length};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            f"    INSERT INTO variants (id, created_by)",
            f"    VALUES ({variable}, @fixture_user_id);",
            "    INSERT INTO copy_number_variations (",
            "        id, variant_id, start_position, end_position, chromosome, length",
            "    )",
            f"    VALUES (NEWID(), {variable}, {start}, {end}, {chromosome}, {length});",
            "END;",
        )
        return variable

    def ensure_biomarker(self, document: dict[str, Any]) -> str:
        variable = self.variable("variant")
        name = _sql_text(document["name"])
        value = _sql_number(document["value"])
        ci_lb = _sql_number(document["ci_lb"])
        ci_ub = _sql_number(document["ci_ub"])
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = variant_id FROM biomarkers",
            f"WHERE biomarker_name = {name} AND biomarker_value = {value}",
            f"  AND ci_lb = {ci_lb} AND ci_ub = {ci_ub};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            f"    INSERT INTO variants (id, created_by)",
            f"    VALUES ({variable}, @fixture_user_id);",
            "    INSERT INTO biomarkers (",
            "        id, variant_id, biomarker_name, biomarker_value, ci_lb, ci_ub",
            "    )",
            f"    VALUES (NEWID(), {variable}, {name}, {value}, {ci_lb}, {ci_ub});",
            "END;",
        )
        return variable

    def ensure_occurrence(
        self,
        variant: str,
        tool: str,
        analysis: str,
    ) -> str:
        variable = self.variable("occurrence")
        self.add(
            f"DECLARE {variable} uniqueidentifier;",
            f"SELECT {variable} = id FROM analysis_specific_variants",
            f"WHERE variant_id = {variant} AND tool_id = {tool}",
            f"  AND analysis_id = {analysis};",
            f"IF {variable} IS NULL",
            "BEGIN",
            f"    SET {variable} = NEWID();",
            "    INSERT INTO analysis_specific_variants (",
            "        id, variant_id, tool_id, analysis_id, created_by",
            "    )",
            f"    VALUES ({variable}, {variant}, {tool}, {analysis}, @fixture_user_id);",
            "END;",
        )
        return variable

    def ensure_annotations(
        self,
        occurrence: str,
        annotations: dict[str, Any],
    ) -> None:
        for name_value, raw_value in annotations.items():
            annotation = self.variable("annotation")
            name = _sql_text(name_value)
            value = _sql_text(annotation_value_to_text(raw_value))
            self.add(
                f"DECLARE {annotation} uniqueidentifier;",
                f"SELECT {annotation} = id FROM annotations",
                f"WHERE annotation_name = {name} AND annotation_value = {value};",
                f"IF {annotation} IS NULL",
                "BEGIN",
                f"    SET {annotation} = NEWID();",
                "    INSERT INTO annotations (",
                "        id, annotation_name, annotation_value, created_by",
                "    )",
                f"    VALUES ({annotation}, {name}, {value}, @fixture_user_id);",
                "END;",
                "IF NOT EXISTS (",
                "    SELECT 1 FROM annotation_maps",
                f"    WHERE annotation_id = {annotation}",
                f"      AND analysis_specific_variant_id = {occurrence}",
                ")",
                "    INSERT INTO annotation_maps (",
                "        annotation_id, analysis_specific_variant_id",
                "    )",
                f"    VALUES ({annotation}, {occurrence});",
            )

    def add_fixture(self, path: Path, document: dict[str, Any]) -> None:
        safe_name = path.name.replace("\r", "_").replace("\n", "_")
        self.add("", f"-- Fixture: {safe_name}")
        patient = self.ensure_patient(document)
        analysis_document = document["analysis"]
        sequences = [
            self.ensure_sequence(patient, sequence)
            for sequence in analysis_document["sequences"]
        ]
        pipeline = self.ensure_pipeline(analysis_document["pipeline"])
        reference_genome = self.ensure_reference_genome(
            analysis_document["reference_genome"]
        )
        analysis = self.ensure_analysis(
            analysis_document,
            pipeline,
            reference_genome,
            sequences,
        )

        for caller in analysis_document["callers"]:
            tool = self.ensure_tool(pipeline, caller)
            for variant_document in caller.get("simple_variants") or []:
                variant = self.ensure_simple_variant(variant_document)
                occurrence = self.ensure_occurrence(variant, tool, analysis)
                self.ensure_annotations(occurrence, variant_document["annotations"])
            for fusion_document in caller.get("fusions") or []:
                variant = self.ensure_fusion(fusion_document)
                self.ensure_occurrence(variant, tool, analysis)
            for cnv_document in caller.get("copy_number_variations") or []:
                variant = self.ensure_cnv(cnv_document)
                occurrence = self.ensure_occurrence(variant, tool, analysis)
                self.ensure_annotations(occurrence, cnv_document["annotations"])
            for biomarker_document in caller.get("biomarkers") or []:
                variant = self.ensure_biomarker(biomarker_document)
                self.ensure_occurrence(variant, tool, analysis)


def build_import_sql(
    fixtures: list[tuple[Path, dict[str, Any]]],
) -> str:
    """Build one fail-safe transaction for all prevalidated fixtures."""
    builder = SqlFixtureBuilder()
    for path, document in fixtures:
        builder.add_fixture(path, document)

    required_tables = (
        "users",
        "patients",
        "patient_identifiers",
        "samples",
        "files",
        "sequences",
        "pipelines",
        "reference_genomes",
        "analyses",
        "seq_ana_maps",
        "tools",
        "pipe_tool_maps",
        "variants",
        "analysis_specific_variants",
        "simple_variants",
        "fusions",
        "copy_number_variations",
        "biomarkers",
        "annotations",
        "annotation_maps",
    )
    schema_checks = [
        (
            f"IF OBJECT_ID(N'dbo.{table}', N'U') IS NULL "
            f"THROW 50000, 'Required MolgenDB table dbo.{table} is missing.', 1;"
        )
        for table in required_tables
    ]
    preamble = [
        "SET NOCOUNT ON;",
        "SET XACT_ABORT ON;",
        *schema_checks,
        "",
        "BEGIN TRY",
        "    BEGIN TRANSACTION;",
        "",
        f"    DECLARE @fixture_user_id uniqueidentifier = '{FIXTURE_USER_ID}';",
        "    IF NOT EXISTS (",
        "        SELECT 1 FROM users WHERE username = "
        + _sql_text(FIXTURE_USERNAME),
        "    )",
        "    BEGIN",
        "        INSERT INTO users (",
        "            id, username, first_name, last_name, created_by",
        "        )",
        "        VALUES (",
        "            @fixture_user_id, "
        + _sql_text(FIXTURE_USERNAME)
        + ", N'EZF', N'Fixture Loader', @fixture_user_id",
        "        );",
        "    END",
        "    ELSE",
        "        SELECT @fixture_user_id = id FROM users",
        "        WHERE username = " + _sql_text(FIXTURE_USERNAME) + ";",
    ]
    body = [f"    {line}" if line else "" for line in builder.lines]
    ending = [
        "",
        "    COMMIT TRANSACTION;",
        "END TRY",
        "BEGIN CATCH",
        "    IF @@TRANCOUNT > 0",
        "        ROLLBACK TRANSACTION;",
        "    THROW;",
        "END CATCH;",
        "",
    ]
    return "\n".join([*preamble, *body, *ending])


def _validate_database_name(database: str) -> None:
    if not re.fullmatch(r"[A-Za-z0-9_-]+", database):
        raise FixtureUploadError(
            "Database name may contain only letters, numbers, underscores, and hyphens."
        )


def execute_sql(sql: str, container: str, database: str) -> None:
    """Stream SQL to sqlcmd inside the selected local database container."""
    if not container.strip():
        raise FixtureUploadError("Database container name must not be empty.")
    _validate_database_name(database)
    container_command = (
        'export SQLCMDPASSWORD="$MSSQL_SA_PASSWORD"; '
        'tool="/opt/mssql-tools18/bin/sqlcmd"; '
        'if [ ! -x "$tool" ]; then tool="/opt/mssql-tools/bin/sqlcmd"; fi; '
        'if [ ! -x "$tool" ]; then '
        'echo "sqlcmd is not installed in the database container." >&2; exit 127; fi; '
        '"$tool" -S localhost -U sa -C -d "$1" -b -r1'
    )
    try:
        result = subprocess.run(
            [
                "docker",
                "exec",
                "-i",
                container,
                "/bin/bash",
                "-lc",
                container_command,
                "fixture-loader",
                database,
            ],
            input=sql,
            text=True,
            capture_output=True,
            check=False,
        )
    except OSError as exc:
        raise FixtureUploadError(
            f"Could not execute Docker for container {container}: {exc}"
        ) from exc

    if result.returncode != 0:
        details = (result.stderr or result.stdout).strip()
        raise FixtureUploadError(
            f"SQL import failed in container {container}: "
            f"{details[:MAX_ERROR_BODY_LENGTH]}"
        )


def apply_edge_cases(sql_file: Path, container: str, database: str) -> None:
    """Apply the optional edge-case SQL after the base fixtures succeed."""
    if not sql_file.is_file():
        raise FixtureUploadError(f"Edge-case SQL file not found: {sql_file}")
    try:
        sql = sql_file.read_text(encoding="utf-8")
    except OSError as exc:
        raise FixtureUploadError(f"Could not read {sql_file}: {exc}") from exc
    execute_sql(sql, container, database)


def build_parser() -> argparse.ArgumentParser:
    """Build the standalone fixture loader command line."""
    parser = argparse.ArgumentParser(
        description=(
            "Validate and load one MolgenDB JSON fixture or all JSON fixtures "
            "in a directory directly into local SQL Server."
        ),
        epilog=(
            "Environment alternatives: MOLGENDB_DB_CONTAINER and "
            "MOLGENDB_DATABASE."
        ),
    )
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument(
        "--file",
        type=Path,
        help="Load exactly one JSON fixture.",
    )
    source.add_argument(
        "--directory",
        type=Path,
        help="Load all directly contained JSON files in filename order.",
    )
    parser.add_argument(
        "--validate-only",
        action="store_true",
        help="Validate selected fixtures without accessing Docker or SQL Server.",
    )
    parser.add_argument(
        "--apply-edge-cases",
        action="store_true",
        help="Apply the SQL edge-case fixture after successful JSON imports.",
    )
    parser.add_argument(
        "--edge-case-file",
        type=Path,
        default=DEFAULT_EDGE_CASE_FILE,
        help=f"SQL fixture used by --apply-edge-cases (default: {DEFAULT_EDGE_CASE_FILE.name}).",
    )
    parser.add_argument(
        "--db-container",
        default=os.environ.get("MOLGENDB_DB_CONTAINER", DEFAULT_DB_CONTAINER),
        help=f"Local SQL Server container (default: {DEFAULT_DB_CONTAINER}).",
    )
    parser.add_argument(
        "--database",
        default=os.environ.get("MOLGENDB_DATABASE", DEFAULT_DATABASE),
        help=f"Database name inside the container (default: {DEFAULT_DATABASE}).",
    )
    return parser


def run(arguments: argparse.Namespace) -> None:
    """Validate every input before performing any database side effect."""
    if arguments.validate_only and arguments.apply_edge_cases:
        raise FixtureUploadError(
            "--apply-edge-cases cannot be combined with --validate-only."
        )
    fixture_paths = discover_fixture_paths(arguments.file, arguments.directory)
    fixtures: list[tuple[Path, dict[str, Any]]] = []
    for path in fixture_paths:
        print(f"Validating {path.name} ...")
        fixtures.append((path, load_fixture(path)))

    if arguments.validate_only:
        print(f"Validated {len(fixtures)} fixture(s); no data was persisted.")
        return

    print(f"Loading {len(fixtures)} fixture(s) into {arguments.database} ...")
    execute_sql(
        build_import_sql(fixtures),
        container=arguments.db_container,
        database=arguments.database,
    )
    print(f"Loaded {len(fixtures)} fixture(s).")

    if arguments.apply_edge_cases:
        print(f"Applying {arguments.edge_case_file.name} ...")
        apply_edge_cases(
            arguments.edge_case_file,
            arguments.db_container,
            arguments.database,
        )
        print(f"Applied {arguments.edge_case_file.name}.")


def main(argv: list[str] | None = None) -> int:
    """Run the loader and convert expected failures into a concise exit code."""
    arguments = build_parser().parse_args(argv)
    try:
        run(arguments)
    except FixtureUploadError as exc:
        print(f"Error: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
