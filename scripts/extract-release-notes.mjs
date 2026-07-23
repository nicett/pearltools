import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { extractReleaseNotes } from "./release-notes.mjs";

const [, , tag, output = "release-notes.md"] = process.argv;
if (!tag) {
  console.error("Usage: node scripts/extract-release-notes.mjs <vX.Y.Z> [output]");
  process.exit(1);
}

try {
  const changelog = await readFile(resolve("CHANGELOG.md"), "utf8");
  const notes = extractReleaseNotes(changelog, tag);
  const outputPath = resolve(output);
  await mkdir(dirname(outputPath), { recursive: true });
  await writeFile(outputPath, notes, "utf8");
  console.log(`Extracted ${tag} release notes to ${outputPath}`);
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
