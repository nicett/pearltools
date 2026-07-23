export function extractReleaseNotes(changelog, tag) {
  if (!/^v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(tag)) {
    throw new Error(`Invalid release tag: ${tag}`);
  }

  const normalized = changelog.replaceAll("\r\n", "\n");
  const lines = normalized.split("\n");
  const escapedTag = tag.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const heading = new RegExp(`^## ${escapedTag}(?: \\([^\\n]+\\))?\\s*$`);
  const start = lines.findIndex((line) => heading.test(line));
  if (start < 0) {
    throw new Error(`CHANGELOG.md has no release section for ${tag}`);
  }

  let end = lines.length;
  for (let index = start + 1; index < lines.length; index += 1) {
    if (/^## v\d+\.\d+\.\d+/.test(lines[index])) {
      end = index;
      break;
    }
  }

  const notes = lines.slice(start, end).join("\n").trim();
  if (!/^### /m.test(notes) || !/^- /m.test(notes)) {
    throw new Error(
      `CHANGELOG.md section for ${tag} must contain a subsection and at least one list item`,
    );
  }
  return `${notes}\n`;
}
