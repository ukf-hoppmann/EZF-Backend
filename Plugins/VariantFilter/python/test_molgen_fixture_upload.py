import argparse
import importlib.util
import json
from pathlib import Path
import subprocess

import pytest # type: ignore

REPOSITORY_ROOT = Path(__file__).resolve().parents[1]
FIXTURE_DIRECTORY = REPOSITORY_ROOT / "docs" / "TestCases" / "molgen"
SCRIPT_PATH = FIXTURE_DIRECTORY / "upload_test_fixtures.py"


def load_uploader_module():
    spec = importlib.util.spec_from_file_location("molgen_fixture_uploader", SCRIPT_PATH)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.fixture
def uploader():
    return load_uploader_module()


def read_fixture(name: str) -> dict:
    return json.loads((FIXTURE_DIRECTORY / name).read_text(encoding="utf-8"))


def test_command_line_uses_direct_database_options_without_api_arguments(uploader):
    parser = uploader.build_parser()
    option_names = parser._option_string_actions

    assert "--db-container" in option_names
    assert "--database" in option_names
    assert "--validate-only" in option_names
    assert "--apply-edge-cases" in option_names
    assert "--base-url" not in option_names
    assert "--api-key" not in option_names
    assert "--timeout" not in option_names


def test_directory_discovery_is_sorted_and_ignores_non_json(tmp_path, uploader):
    (tmp_path / "20_second.json").write_text("{}", encoding="utf-8")
    (tmp_path / "10_first.json").write_text("{}", encoding="utf-8")
    (tmp_path / "notes.txt").write_text("ignored", encoding="utf-8")

    paths = uploader.discover_fixture_paths(None, tmp_path)

    assert [path.name for path in paths] == ["10_first.json", "20_second.json"]


def test_all_versioned_json_fixtures_pass_local_validation(uploader):
    fixture_names = [
        "01_single_patient_single_analysis.json",
        "02_second_patient_shared_variants.json",
        "03_first_patient_second_analysis.json",
        "04_multi_caller_analysis.json",
    ]

    for fixture_name in fixture_names:
        document = read_fixture(fixture_name)
        uploader.validate_fixture_document(document, Path(fixture_name))


def test_validation_reports_the_precise_missing_field(uploader):
    document = read_fixture("01_single_patient_single_analysis.json")
    del document["analysis"]["pipeline"]["pipeline_name"]

    with pytest.raises(
        uploader.FixtureUploadError,
        match=r"analysis\.pipeline\.pipeline_name",
    ):
        uploader.validate_fixture_document(document, Path("invalid.json"))


@pytest.mark.parametrize(
    ("value", "expected"),
    [
        (True, "True"),
        (False, "False"),
        (["TP53", "BRCA1"], "TP53,BRCA1"),
        (7.5, "7.5"),
        ("heterozygous", "heterozygous"),
    ],
)
def test_annotation_values_match_the_existing_database_representation(
    uploader, value, expected
):
    assert uploader.annotation_value_to_text(value) == expected


def test_generated_sql_is_atomic_idempotent_and_covers_all_variant_tables(uploader):
    document = read_fixture("01_single_patient_single_analysis.json")
    document["first_name"] = "Test O'Brien"

    sql = uploader.build_import_sql(
        [(Path("01_single_patient_single_analysis.json"), document)]
    )

    assert "SET XACT_ABORT ON;" in sql
    assert "BEGIN TRANSACTION;" in sql
    assert "COMMIT TRANSACTION;" in sql
    assert "BEGIN CATCH" in sql
    assert "IF NOT EXISTS" in sql
    assert "analysis_specific_variants" in sql
    assert "simple_variants" in sql
    assert "copy_number_variations" in sql
    assert "fusions" in sql
    assert "biomarkers" in sql
    assert "annotation_maps" in sql
    assert "Test O''Brien" in sql
    assert "api_key" not in sql.lower()
    assert "http" not in sql.lower()


def test_database_execution_streams_sql_to_sqlcmd_without_host_credentials(
    monkeypatch, uploader
):
    captured = {}

    def fake_run(command, **kwargs):
        captured["command"] = command
        captured["kwargs"] = kwargs
        return subprocess.CompletedProcess(command, 0, stdout="", stderr="")

    monkeypatch.setattr(uploader.subprocess, "run", fake_run)

    uploader.execute_sql(
        "SELECT 1;",
        container="ezf-dev-db-1",
        database="molgendb",
    )

    assert captured["command"][:3] == ["docker", "exec", "-i"]
    assert "ezf-dev-db-1" in captured["command"]
    assert captured["kwargs"]["input"] == "SELECT 1;"
    assert captured["kwargs"]["text"] is True
    assert captured["kwargs"]["capture_output"] is True
    assert any(
        "MSSQL_SA_PASSWORD" in argument
        for argument in captured["command"]
    )


def test_validate_only_never_executes_docker(monkeypatch, uploader):
    called = False

    def fail_if_called(*_args, **_kwargs):
        nonlocal called
        called = True
        raise AssertionError("database execution must not occur")

    monkeypatch.setattr(uploader, "execute_sql", fail_if_called)
    arguments = argparse.Namespace(
        file=FIXTURE_DIRECTORY / "01_single_patient_single_analysis.json",
        directory=None,
        validate_only=True,
        apply_edge_cases=False,
        edge_case_file=FIXTURE_DIRECTORY / "05_edge_cases.sql",
        db_container="ezf-dev-db-1",
        database="molgendb",
    )

    uploader.run(arguments)

    assert called is False


def test_invalid_later_fixture_prevents_any_database_write(
    tmp_path, monkeypatch, uploader
):
    valid = read_fixture("01_single_patient_single_analysis.json")
    invalid = read_fixture("02_second_patient_shared_variants.json")
    del invalid["analysis"]["reference_genome"]
    (tmp_path / "01_valid.json").write_text(json.dumps(valid), encoding="utf-8")
    (tmp_path / "02_invalid.json").write_text(json.dumps(invalid), encoding="utf-8")
    called = False

    def fail_if_called(*_args, **_kwargs):
        nonlocal called
        called = True
        raise AssertionError("database execution must not occur")

    monkeypatch.setattr(uploader, "execute_sql", fail_if_called)
    arguments = argparse.Namespace(
        file=None,
        directory=tmp_path,
        validate_only=False,
        apply_edge_cases=False,
        edge_case_file=FIXTURE_DIRECTORY / "05_edge_cases.sql",
        db_container="ezf-dev-db-1",
        database="molgendb",
    )

    with pytest.raises(
        uploader.FixtureUploadError,
        match=r"analysis\.reference_genome",
    ):
        uploader.run(arguments)

    assert called is False


def test_sqlcmd_failure_is_reported_as_fixture_error(monkeypatch, uploader):
    def fake_run(command, **_kwargs):
        return subprocess.CompletedProcess(
            command,
            1,
            stdout="",
            stderr="database constraint failed",
        )

    monkeypatch.setattr(uploader.subprocess, "run", fake_run)

    with pytest.raises(
        uploader.FixtureUploadError,
        match="database constraint failed",
    ):
        uploader.execute_sql(
            "SELECT 1;",
            container="ezf-dev-db-1",
            database="molgendb",
        )
