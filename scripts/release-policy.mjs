export function validateDraftOnlyReleaseWorkflow(workflow) {
  const executableLines = workflow
    .split(/\r?\n/)
    .filter((line) => !line.trimStart().startsWith("#"))
    .join("\n");
  const failures = [];

  if (!/^\s*draft:\s*true(?:\s*#.*)?$/m.test(executableLines)) {
    failures.push("release workflow must create GitHub Release as a draft");
  }

  const automaticPublishPatterns = [
    /^\s*draft:\s*false\b/m,
    /\bgh\s+release\s+edit\b[^\n]*--draft(?:=|\s+)false\b/i,
    /\bgh\s+api\b[\s\S]{0,500}(?:--field|-f)\s+draft=false\b/i,
  ];

  if (automaticPublishPatterns.some((pattern) => pattern.test(executableLines))) {
    failures.push("release workflow must not publish a draft automatically");
  }

  return failures;
}
