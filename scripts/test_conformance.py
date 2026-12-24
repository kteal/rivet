"""Small fixtures for the report's CI contract. Run with unittest discovery."""

from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import conformance as report


class TestConformance(unittest.TestCase):
    def test_audit_and_support_use_all_claims(self):
        claims = Counter(supported=2, partial=1, gap=1, unimplemented=1, unaudited=3)
        self.assertEqual(report.metrics(claims), {"Supported": 2, "Audited": 5})
        with tempfile.TemporaryDirectory() as directory:
            site = Path(directory)
            report.publish(site, "report", claims)
            for name, rate in [("claims", "25.0%"), ("audit", "62.5%")]:
                data = json.loads((site / f"c23-{name}.json").read_text())
                self.assertEqual(data["message"], rate)
                self.assertEqual(data["schemaVersion"], 1)

    def test_review_status_and_outcomes_are_independent(self):
        for bad in ["ignored", "missing", "failed", "skipped"]:
            self.assertIsNotNone(report.check_claim("supported", ["passed", bad]))
        self.assertIsNotNone(report.check_claim("supported", []))
        self.assertIsNotNone(report.check_claim("gap", ["passed"]))
        self.assertIsNone(report.check_claim("gap", ["ignored"]))
        self.assertIsNone(report.check_claim("partial", ["ignored", "passed"]))
        self.assertIsNotNone(report.check_claim("unaudited", ["passed"]))

    def test_omitted_tests_are_only_ignored_if_listed_as_ignored(self):
        cases = {name: {"ignored": name == "gap"} for name in ["ok", "gap", "bad", "absent"]}
        inventory = json.dumps({"rust-suites": {"rivet::test": {"testcases": cases}}})
        junit = BytesIO(b"""<testsuites><testsuite name="rivet::test">
            <testcase name="ok"/><testcase name="bad"><failure/></testcase>
        </testsuite></testsuites>""")
        results = report.read_results(junit, inventory)
        self.assertEqual(results, {
            ("rivet::test", "ok"): "passed",
            ("rivet::test", "gap"): "ignored",
            ("rivet::test", "bad"): "failed",
        })

    def test_unknown_and_detached_tags_are_errors(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(report, "ROOT", Path(directory)):
            tests = Path(directory) / "tests"
            tests.mkdir()
            for text in ["// C23: 6.1/missing\n#[test]\nfn test() {}", "// C23:"]:
                (tests / "suite.rs").write_text(text)
                with self.assertRaises(ValueError):
                    report.discover({})

    def test_moving_a_test_only_changes_the_generated_link(self):
        claim = report.Claim("Expressions", "language", "supported", "Test", "6.5", "url")
        with tempfile.TemporaryDirectory() as directory, patch.object(report, "ROOT", Path(directory)):
            tests = Path(directory) / "tests"
            tests.mkdir()
            path = tests / "suite.rs"
            tag = "// C23: 6.5/example\n#[test]\nfn test() {}"
            for offset in (0, 2):
                path.write_text("\n" * offset + tag)
                evidence, locations = report.discover({"6.5/example": claim})
                self.assertEqual(evidence["6.5/example"], [("suite", "test")])
                self.assertEqual(locations["suite", "test"], 3 + offset)
            path.write_text(tag.replace("#[test]", ""))
            with self.assertRaises(ValueError):
                report.discover({"6.5/example": claim})
