# Conformance tracking

[Open the report](https://kteal.github.io/rivet/) · [Browse the catalog](conformance/)

The badges describe the tracked language claims. They do not measure the fraction
of ISO C implemented. A passing test demonstrates specific behavior on Rivet's
target. Reviewing the rule, the test inputs and the assertions still takes a human.

## Scope and scoring

| Area | Scope | Reference |
| --- | --- | --- |
| Language | Translation, execution and language rules from sections 5 and 6 | [WG14 N3220](https://www.open-std.org/jtc1/sc22/wg14/www/docs/n3220.pdf) |
| Hosted library | Reduced test headers and interoperability with target glibc, grouped by header | [N3220 section 7](https://www.open-std.org/jtc1/sc22/wg14/www/docs/n3220.pdf#page=204) |
| RV32 ABI | Calling convention, layout and target limits | [RISC-V psABI](https://riscv-non-isa.github.io/riscv-elf-psabi-doc/) |

N3220 is the pinned public working draft. Clause numbers can differ in other
revisions. The catalog samples specific behaviors across language sections.
It excludes editorial material, future directions and annexes. It does not
enumerate every normative sentence, library function or platform obligation.

Each claim counts once in its area regardless of how many tests refer to it.
**Supported** counts only reviewed, fully supported claims. **Audited** counts
all claims with a recorded assessment, including gaps and unimplemented features.
Both use all cataloged claims in that area as their denominator. Adding new
claims can change the percentages without a compiler change. Keep each claim
focused on one independently reviewable behavior. Add examples to an existing
claim when only the input changes.

| Review status | Evidence required for publication |
| --- | --- |
| Supported | At least one linked test, all passing |
| Partial | At least one pass, with the scope of the limitation recorded |
| Known gap | At least one ignored reproducer for a confirmed failure |
| Unimplemented | Reviewed as absent, no linked tests |
| Unaudited | Awaiting review, no linked tests |

Evidence is measured independently. A failed or missing test blocks publication
and leaves the reviewed status unchanged. An ignored reproducer records a
previous finding. Normal CI does not rerun it to confirm it still fails.

## Run locally

Inside `nix develop`, run `python3 scripts/conformance.py` and open
`target/conformance/index.html`. This uses Python 3.11+ and runs the full
suite once with the nextest CI profile. The test inventory identifies ignored
cases that the JUnit report omits. To reuse results from the same checkout and
test selection, supply `--junit PATH --inventory PATH` with JUnit XML and
the JSON output of `cargo nextest list --profile ci --locked --all-targets
--all-features --message-format json`.

On successful pushes to `main`, CI publishes the HTML and both language badge
endpoints to Pages. The report links to test definitions at the tested commit.
Locally, links open the working tree. Generated reports stay out of Git.

## Add or review a claim

1. Find the relevant [section file](conformance/). Use a clause, optional
   paragraph and stable short name, such as `6.5.16p5/selection`. Check the
   PDF page number in `[pages]` against the draft. ABI keys are local categories.
2. Put the claim under its reviewed status. Place a tag immediately above a
   top-level Rust test in `tests/*.rs`. Multiple keys can share one line.

   ```rust
   // C23: 6.5.16p2/integer, 6.5.16p5/selection
   #[test]
   fn qemu_conditional_evaluates_condition_once_and_only_selected_branch() {
       // ...
   }
   ```

   Use `// ABI: ABI.1/registers` for target checks. Keep untagged tests for
   implementation details, project limits and other behaviors outside the catalog.
3. For a suspected gap, run the reproducer explicitly with
   `cargo test --test sema -- --ignored TEST_NAME`. Review the failure before
   tagging it. When fixed, remove the ignore attribute and update the catalog.
4. Rerun the report and inspect the evidence links. Use defined C programs
   for runtime expectations and constraint violations for diagnostic tests.
