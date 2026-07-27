import { readFile } from "node:fs/promises";
import { extractReleaseNotes } from "./release-notes.mjs";
import { validateDraftOnlyReleaseWorkflow } from "./release-policy.mjs";

const root = new URL("../", import.meta.url);
const read = (path) => readFile(new URL(path, root), "utf8");

const [packageJson, tauriConfig, cargoToml, cargoLock, changelog, readme, readmeZh, releaseWorkflow] =
  await Promise.all([
    read("package.json").then(JSON.parse),
    read("src-tauri/tauri.conf.json").then(JSON.parse),
    read("Cargo.toml"),
    read("Cargo.lock"),
    read("CHANGELOG.md"),
    read("README.md"),
    read("README.zh-CN.md"),
    read(".github/workflows/build.yml"),
  ]);

const version = packageJson.version;
const failures = [];
const expect = (condition, message) => {
  if (!condition) failures.push(message);
};

expect(/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version), `Invalid SemVer: ${version}`);
expect(tauriConfig.version === version, `src-tauri/tauri.conf.json is ${tauriConfig.version}, expected ${version}`);
expect(
  new RegExp(`^version = "${version.replaceAll(".", "\\.")}"$`, "m").test(cargoToml),
  `Cargo.toml workspace version is not ${version}`,
);

for (const crate of ["pearl-exchange", "pearl-mining", "pearl-system", "pearl-wallet", "pearltools"]) {
  const escaped = crate.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = cargoLock.match(new RegExp(`name = "${escaped}"\\r?\\nversion = "([^"]+)"`));
  expect(match?.[1] === version, `Cargo.lock ${crate} is ${match?.[1] ?? "missing"}, expected ${version}`);
}

try {
  extractReleaseNotes(changelog, `v${version}`);
} catch (error) {
  failures.push(error instanceof Error ? error.message : String(error));
}
expect(readme.includes(`version-${version}-blue`), `README.md badge is not ${version}`);
expect(readmeZh.includes(`version-${version}-blue`), `README.zh-CN.md badge is not ${version}`);
failures.push(...validateDraftOnlyReleaseWorkflow(releaseWorkflow));

const releaseTag = process.env.RELEASE_TAG;
if (releaseTag) {
  expect(releaseTag === `v${version}`, `Git tag ${releaseTag} does not match v${version}`);
}

if (failures.length > 0) {
  console.error("Release metadata verification failed:");
  for (const failure of failures) console.error(`- ${failure}`);
  process.exit(1);
}

console.log(`Release metadata verified for v${version}${releaseTag ? ` (${releaseTag})` : ""}.`);
