"""Check reviewed claims against a single nextest run and build the Pages site."""

import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass
from html import escape
import json
import os
from pathlib import Path
import re
from string import Template
import subprocess
import sys
import tomllib
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ROOT / "docs/conformance"
SPEC = "https://www.open-std.org/jtc1/sc22/wg14/www/docs/n3220.pdf"
ABI = "https://riscv-non-isa.github.io/riscv-elf-psabi-doc/"
DOMAINS = {"language": "C23 language", "library": "Hosted library", "abi": "RV32 ABI"}
STATES = {
    "supported": "Supported", "partial": "Partial", "gap": "Known gap",
    "unimplemented": "Unimplemented", "unaudited": "Unaudited",
}
KEY = re.compile(r"((?:[567]|ABI)(?:\.\d+)+)(?:p(\d+))?/[a-z0-9-]+")
TAG = re.compile(r"// (C23|ABI): (.+)")
NEXT = ["cargo", "nextest"]
OPTIONS = ["--profile", "ci", "--locked", "--all-targets", "--all-features"]


@dataclass(frozen=True)
class Claim:
    section: str
    domain: str
    state: str
    text: str
    ref: str
    url: str

    def order(self):
        return [int(n) for n in re.findall(r"\d+", self.ref)]


def read_catalog():
    claims = {}
    for path in sorted(CATALOG.glob("*.toml")):
        data = tomllib.loads(path.read_text())
        domain = data.pop("domain")
        section = data.pop("title")
        pages = data.pop("pages", {})
        for state, entries in data.items():
            if state not in STATES:
                raise ValueError(f"{path.name} has unknown state {state}")
            for key, text in entries.items():
                match = KEY.fullmatch(key)
                if not match or key in claims or not text.strip():
                    raise ValueError(f"{path.name} has an invalid or duplicate claim {key}")
                clause, paragraph = match.groups()
                expected = {"5": "language", "6": "language", "7": "library", "A": "abi"}
                if expected[key[0]] != domain:
                    raise ValueError(f"{key} belongs in {expected[key[0]]}")
                if domain == "abi":
                    url = ABI
                    ref = {"ABI.1": "Calling convention", "ABI.2": "Data layout"}[clause]
                else:
                    url = f"{SPEC}#page={pages[clause]}"
                    ref = clause + (f" ¶{paragraph}" if paragraph else "")
                claims[key] = Claim(section, domain, state, text, ref, url)
    for domain in DOMAINS:
        if not any(c.domain == domain for c in claims.values()):
            raise ValueError(f"Missing {domain} catalog")
    return claims


def discover(claims):
    evidence = defaultdict(list)
    locations = {}
    for path in sorted((ROOT / "tests").glob("*.rs")):
        pending = []
        in_test = False
        for number, line in enumerate(path.read_text().splitlines(), 1):
            if re.match(r"\s*//\s*(C23|ABI)\b", line):
                tag = TAG.fullmatch(line)
                if not tag or in_test:
                    raise ValueError(f"Malformed test tag at {path.name}:{number}")
                for key in tag[2].split(", "):
                    if key not in claims or key in pending:
                        raise ValueError(f"Unknown or repeated tag {key} at {path.name}:{number}")
                    if (tag[1] == "ABI") != (claims[key].domain == "abi"):
                        raise ValueError(f"Wrong tag family for {key}")
                    pending.append(key)
            elif pending:
                if line == "#[test]":
                    in_test = True
                    continue
                if in_test and line.startswith("#["):
                    continue
                function = re.match(r"fn (\w+)\(", line)
                if not function or not in_test:
                    raise ValueError(f"Expected a top-level test at {path.name}:{number}")
                test = (path.stem, function[1])
                locations[test] = number
                for key in pending:
                    evidence[key].append(test)
                pending.clear()
                in_test = False
        if pending:
            raise ValueError(f"Orphaned test tags in {path.name}")
    return evidence, locations


def run_suite():
    # JUnit omits ignored tests. Listing the same selection distinguishes them
    # from missing evidence without executing any test again.
    inventory = subprocess.check_output(
        NEXT + ["list", *OPTIONS, "--message-format", "json"], cwd=ROOT
    )
    meta = json.loads(inventory)["rust-build-meta"]
    directory = Path(meta["target-directory"]) / "nextest/ci"
    junit = directory / "junit.xml"
    junit.unlink(missing_ok=True)
    run = subprocess.run(NEXT + ["run", *OPTIONS], cwd=ROOT)
    if run.returncode and not junit.exists():
        raise ValueError("Nextest failed before writing JUnit results")
    return junit, inventory, run.returncode


def read_results(junit, inventory):
    suites = json.loads(inventory)["rust-suites"]
    results = {}
    for suite, data in suites.items():
        for name, info in data["testcases"].items():
            if info["ignored"]:
                results[suite, name] = "ignored"
    root = ET.parse(junit).getroot()
    if root.tag != "testsuites" or not root.findall("testsuite"):
        raise ValueError("Expected a nextest JUnit report")
    for suite in root.findall("testsuite"):
        for case in suite.findall("testcase"):
            key = (suite.attrib["name"], case.attrib["name"])
            if key[1] not in suites.get(key[0], {}).get("testcases", {}):
                raise ValueError(f"JUnit test absent from the inventory: {key}")
            if case.find("failure") is not None or case.find("error") is not None:
                results[key] = "failed"
            elif case.find("skipped") is not None:
                results[key] = "skipped"
            else:
                results[key] = "passed"
    return results


def check_claim(state, outcomes):
    if set(outcomes) - {"passed", "ignored"}:
        return "failed, skipped or missing evidence"
    if state == "supported" and set(outcomes) != {"passed"}:
        return "supported claims need passing evidence only"
    if state == "partial" and "passed" not in outcomes:
        return "partial claims need a passing example"
    if state == "gap" and "ignored" not in outcomes:
        return "known gaps need an ignored reproducer"
    if state in {"unaudited", "unimplemented"} and outcomes:
        return "review the status of this tagged claim"
    return None


def metrics(counts):
    total = counts.total()
    return {"Supported": counts["supported"], "Audited": total - counts["unaudited"]}


def percent(value, total):
    return f"{value / total:.1%}"


def source_link(test, line):
    suite, _ = test
    path = f"tests/{suite}.rs"
    if sha := os.getenv("GITHUB_SHA"):
        repo = os.environ["GITHUB_REPOSITORY"]
        return f"https://github.com/{repo}/blob/{sha}/{path}#L{line}"
    return (ROOT / path).as_uri() + f"#L{line}"


def test_links(tests, locations, results):
    if not tests:
        return "—"
    counts = Counter(results[test] for test in tests)
    label = " · ".join(f"{n} {outcome}" for outcome, n in sorted(counts.items()))
    links = []
    for test in tests:
        url = escape(source_link(test, locations[test]))
        name = escape("::".join(test))
        links.append(f'<a href="{url}">{name} ({results[test]})</a>')
    return f'<details><summary>{label}</summary>{"".join(links)}</details>'


def render(claims, evidence, locations, results):
    counts = {d: Counter() for d in DOMAINS}
    sections = defaultdict(list)
    errors = []
    for key, claim in sorted(claims.items(), key=lambda pair: pair[1].order()):
        tests = evidence[key]
        outcomes = [results[t] for t in tests]
        issue = check_claim(claim.state, outcomes)
        if issue:
            errors.append(f"{key}: {issue} ({', '.join(outcomes) or 'none'})")
        counts[claim.domain][claim.state] += 1
        links = test_links(tests, locations, results)
        description = re.sub(r"`([^`]+)`", r"<code>\1</code>", escape(claim.text))
        sections[claim.domain, claim.section].append(
            f'<tr data-state="{claim.state}"><td><a href="{claim.url}">{claim.ref}</a></td>'
            f'<td>{description}</td><td><span class="{claim.state}">{STATES[claim.state]}</span></td>'
            f'<td>{links}</td></tr>'
        )

    cards, tables = [], []
    for domain, title in DOMAINS.items():
        total = counts[domain].total()
        cards.append(f'<article><h2><a href="#{domain}">{title}</a></h2>')
        for label, value in metrics(counts[domain]).items():
            rate = percent(value, total)
            print(f"{title} {label.lower()}: {value}/{total} ({rate})")
            cards.append(
                f'<p>{label} <b>{rate}</b> <small>{value}/{total}</small></p>'
                f'<progress aria-label="{label}" value="{value}" max="{total}"></progress>'
            )
        cards.append("</article>")
        tables.append(f'<div id="{domain}"><h2>{title}</h2>')
        for (category, section), rows in sections.items():
            if category != domain:
                continue
            tables.append(
                f'<section><h3>{escape(section)}</h3><div class="scroll"><table>'
                '<thead><tr><th>Standard</th><th>Claim</th><th>Status</th><th>Evidence</th></tr></thead>'
                f'<tbody>{"".join(rows)}</tbody></table></div></section>'
            )
        tables.append("</div>")

    template = Template(Path(__file__).with_suffix(".html").read_text())
    html = template.substitute(
        cards="\n".join(cards), tables="\n".join(tables),
        options="".join(f'<option value="{k}">{v}</option>' for k, v in STATES.items()),
    )
    return html, counts["language"], errors


def publish(site, html, counts):
    site.mkdir(exist_ok=True, parents=True)
    (site / "index.html").write_text(html)
    for metric, value in metrics(counts).items():
        supported = metric == "Supported"
        badge = {
            "schemaVersion": 1,
            "label": "C23 tracked claims" if supported else "C23 claims audited",
            "message": percent(value, counts.total()),
            "color": "086c83" if supported else "6054a3",
        }
        name = "c23-claims.json" if supported else "c23-audit.json"
        (site / name).write_text(json.dumps(badge) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--site", type=Path, default=ROOT / "target/conformance")
    parser.add_argument("--junit", type=Path, help="reuse a nextest CI profile JUnit report")
    parser.add_argument("--inventory", type=Path, help="matching nextest list JSON")
    args = parser.parse_args()
    if bool(args.junit) != bool(args.inventory):
        parser.error("supply --junit and --inventory together")
    claims = read_catalog()
    evidence, locations = discover(claims)
    if args.junit:
        junit, inventory, failed = args.junit, args.inventory.read_bytes(), False
    else:
        junit, inventory, failed = run_suite()
    observed = read_results(junit, inventory)
    results = {t: observed.get((f"rivet::{t[0]}", t[1]), "missing") for t in locations}
    html, counts, errors = render(claims, evidence, locations, results)
    print(f"{len(locations)} tagged tests", dict(Counter(results.values())))
    for test, outcome in results.items():
        if outcome in {"failed", "missing", "skipped"}:
            print(f"{outcome}: {'::'.join(test)}", file=sys.stderr)
    for error in errors:
        print(error, file=sys.stderr)
    if failed or errors or "failed" in observed.values():
        return 1
    publish(args.site, html, counts)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, ET.ParseError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
