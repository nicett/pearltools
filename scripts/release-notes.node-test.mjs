import assert from "node:assert/strict";
import test from "node:test";
import { extractReleaseNotes } from "./release-notes.mjs";
import { validateDraftOnlyReleaseWorkflow } from "./release-policy.mjs";

const changelog = `# Changelog

## v1.2.0 (2026-07-23)

### Added
- Current release item

## v1.1.0 (2026-07-01)

### Fixed
- Previous release item
`;

test("extracts only the requested release section", () => {
  const notes = extractReleaseNotes(changelog, "v1.2.0");
  assert.match(notes, /^## v1\.2\.0/);
  assert.match(notes, /Current release item/);
  assert.doesNotMatch(notes, /Previous release item/);
});

test("supports CRLF changelogs", () => {
  const notes = extractReleaseNotes(changelog.replaceAll("\n", "\r\n"), "v1.1.0");
  assert.match(notes, /Previous release item/);
});

test("rejects a missing or empty release section", () => {
  assert.throws(() => extractReleaseNotes(changelog, "v9.9.9"), /no release section/);
  assert.throws(
    () => extractReleaseNotes("## v1.2.0\n\nNo structured notes\n", "v1.2.0"),
    /must contain a subsection/,
  );
});

test("accepts a workflow that leaves the release as a draft", () => {
  const failures = validateDraftOnlyReleaseWorkflow(`
    - uses: softprops/action-gh-release@v3
      with:
        draft: true # manual review required
  `);
  assert.deepEqual(failures, []);
});

test("rejects workflows that omit draft creation", () => {
  const failures = validateDraftOnlyReleaseWorkflow(`
    - uses: softprops/action-gh-release@v3
  `);
  assert.match(failures.join("\n"), /must create GitHub Release as a draft/);
});

test("rejects workflows that automatically publish the draft", () => {
  for (const workflow of [
    "draft: false",
    "draft: true\nrun: gh release edit v1.0.0 --draft=false",
    "draft: true\nrun: gh api repos/example/releases/1 -f draft=false",
  ]) {
    const failures = validateDraftOnlyReleaseWorkflow(workflow);
    assert.match(failures.join("\n"), /must not publish a draft automatically/);
  }
});
