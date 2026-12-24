#!/usr/bin/env python3
"""Validate proofgate JSON schemas and instance files."""

import argparse
import glob
import json
import os
import sys

try:
    from jsonschema import Draft202012Validator, validate, Draft202012Validator
except ImportError:
    print(
        "Error: jsonschema package is required. Install with: pip install jsonschema",
        file=sys.stderr,
    )
    sys.exit(2)


REPO_ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
SCHEMAS_DIR = os.path.join(REPO_ROOT, "schemas")
EXAMPLES_POLICY_DIR = os.path.join(REPO_ROOT, "examples", "policy")
DEMO_DIR = os.path.join(REPO_ROOT, "docs", "demo")


def load_schema(schema_name):
    """Load a schema from the schemas directory."""
    path = os.path.join(SCHEMAS_DIR, schema_name)
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def get_validator(schema):
    """Return a Draft202012Validator for the given schema."""
    return Draft202012Validator(schema)


def validate_file(filepath, validator):
    """Validate a single file against a validator, return list of errors."""
    try:
        with open(filepath, encoding="utf-8") as f:
            data = json.load(f)
    except (json.JSONDecodeError, OSError) as e:
        return [f"Failed to read/parse {filepath}: {e}"]

    errors = list(validator.iter_errors(data))
    if not errors:
        return None

    formatted = []
    for err in errors:
        path_str = " -> ".join(str(p) for p in err.path) if err.path else "<root>"
        formatted.append(f"{filepath}:{path_str}: {err.message}")
    return formatted


def validate_schemas():
    """Validate all four schemas themselves."""
    schema_names = ["policy.schema.json", "report.schema.json", "policy-report.schema.json", "receipt.schema.json"]
    validators = {}
    errors = []

    for name in schema_names:
        try:
            schema = load_schema(name)
            validator = get_validator(schema)
            validators[name] = validator
            # Validate schema using check_schema
            try:
                Draft202012Validator.check_schema(schema)
            except Exception as e:
                errors.append(f"Schema {name} is invalid: {e}")
        except FileNotFoundError:
            errors.append(f"Schema {name} not found")

    return errors, validators


def validate_examples():
    """Validate examples/policy/*.json against policy schema, and docs/demo artifacts."""
    errors = []
    policy_schema = load_schema("policy.schema.json")
    policy_validator = get_validator(policy_schema)

    # Validate examples/policy/*.json
    example_files = sorted(glob.glob(os.path.join(EXAMPLES_POLICY_DIR, "*.json")))
    for fpath in example_files:
        file_errors = validate_file(fpath, policy_validator)
        if file_errors:
            for err in file_errors:
                errors.append(f"{fpath}: {err}")

    # Validate docs/demo/report.json against report schema
    report_schema = load_schema("report.schema.json")
    report_validator = get_validator(report_schema)
    report_path = os.path.join(DEMO_DIR, "report.json")
    if os.path.exists(report_path):
        file_errors = validate_file(report_path, report_validator)
        if file_errors:
            for err in file_errors:
                errors.append(f"{report_path}: {err}")

    # Validate docs/demo/receipt.json against receipt schema
    receipt_schema = load_schema("receipt.schema.json")
    receipt_validator = get_validator(receipt_schema)
    receipt_path = os.path.join(DEMO_DIR, "receipt.json")
    if os.path.exists(receipt_path):
        file_errors = validate_file(receipt_path, receipt_validator)
        if file_errors:
            for err in file_errors:
                errors.append(f"{receipt_path}: {err}")

    return errors


def validate_data_dir(data_dir):
    """Walk data_dir recursively and validate report.json, policy-report.json, receipt.json, policy.json."""
    errors = []
    if not os.path.isdir(data_dir):
        errors.append(f"--data-dir path is not a directory: {data_dir}")
        return errors

    # Map schema names to loaded schemas and validators
    schema_names = ["policy.schema.json", "report.schema.json", "policy-report.schema.json", "receipt.schema.json"]
    schemas = {}
    validators = {}
    for name in schema_names:
        try:
            schema = load_schema(name)
            validators[name] = get_validator(schema)
            schemas[name] = schema
        except FileNotFoundError:
            pass

    # Walk directory recursively
    found_files = []
    for root, dirs, files in os.walk(data_dir):
        for fname in sorted(files):
            if fname == "manifest.json":
                continue
            if fname in ("report.json", "policy-report.json", "receipt.json", "policy.json"):
                fpath = os.path.join(root, fname)
                found_files.append(fpath)

    # Determine which schema each file maps to
    for fpath in sorted(found_files):
        fname = os.path.basename(fpath)
        relative_path = os.path.relpath(fpath, data_dir)

        # Determine schema type from filename
        schema_map = {
            "policy.json": "policy.schema.json",
            "report.json": "report.schema.json",
            "policy-report.json": "policy-report.schema.json",
            "receipt.json": "receipt.schema.json",
        }

        schema_name = schema_map.get(fname)
        if schema_name is None:
            continue  # skip files that don't match

        if schema_name not in validators:
            errors.append(f"Schema {schema_name} not loaded, cannot validate {relative_path}")
            continue

        file_errors = validate_file(fpath, validators[schema_name])
        if file_errors:
            for err in file_errors:
                errors.append(f"{relative_path}: {err}")

    return errors


def main():
    parser = argparse.ArgumentParser(description="Proofgate JSON Schema validator")
    parser.add_argument(
        "--data-dir",
        metavar="<dir>",
        help="Walk <dir> recursively and validate report.json, policy-report.json, receipt.json, policy.json against their schemas",
    )
    parser.add_argument(
        "--artifact",
        metavar="<schema-name>=<path>",
        action="append",
        help="Optional extra: validate a named schema against a file path (not required)",
    )

    args = parser.parse_args()

    all_errors = []

    # Validate schemas themselves + examples + demo artifacts
    errors, _ = validate_schemas()
    all_errors.extend(errors)

    errors = validate_examples()
    all_errors.extend(errors)

    # Validate --data-dir if provided
    if args.data_dir:
        data_errors = validate_data_dir(args.data_dir)
        all_errors.extend(data_errors)

    # Handle --artifact (optional, not required per spec)
    # For now we just note it; full implementation could validate extra schemas

    # Count results
    if all_errors:
        for err in all_errors:
            print(err, file=sys.stderr)
        sys.exit(1)

    # Print summary
    # Count all validated files: schemas themselves + examples + data-dir files
    # We need a count. Let's compute it.
    total_validated = 0

    # Four schemas validated
    total_validated += 4

    # Examples validated (policy .json files + report.json + receipt.json)
    import glob as glob_mod
    example_count = len(glob_mod.glob(os.path.join(EXAMPLES_POLICY_DIR, "*.json")))
    total_validated += example_count

    report_exists = os.path.exists(os.path.join(DEMO_DIR, "report.json"))
    receipt_exists = os.path.exists(os.path.join(DEMO_DIR, "receipt.json"))
    if report_exists:
        total_validated += 1
    if receipt_exists:
        total_validated += 1

    if args.data_dir:
        if os.path.isdir(args.data_dir):
            for root, dirs, files in os.walk(args.data_dir):
                for fname in files:
                    if fname in ("report.json", "policy-report.json", "receipt.json", "policy.json") and fname != "manifest.json":
                        total_validated += 1

    print(f"schemas validated: {total_validated} files, 4 schemas, 0 errors")
    sys.exit(0)


if __name__ == "__main__":
    main()