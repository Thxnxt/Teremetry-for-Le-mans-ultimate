import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

// npm version has already updated package.json and will commit staged files.
const version = JSON.parse(readFileSync("package.json", "utf8")).version;
if (!/^\d+\.\d+\.\d+(?:-(?:alpha|beta|rc)\.\d+)?$/.test(version)) throw new Error("Expected X.Y.Z or X.Y.Z-beta.N (also alpha/rc)");

const edits = [
  ["src-tauri/tauri.conf.json", /("version": ")[^"]+"/],
  ["src-tauri/Cargo.toml", /^(version = ")[^"]+"/m],
  ["Cargo.lock", /(name = "teremety"\r?\nversion = ")[^"]+"/],
].map(([path, pattern]) => {
  const original = readFileSync(path, "utf8");
  if (!pattern.test(original)) throw new Error(`Missing version in ${path}`);
  return [path, original.replace(pattern, (_, prefix) => prefix + version + '"')];
});

for (const [path, content] of edits) writeFileSync(path, content);
if(process.env.npm_config_git_tag_version!=="false" && process.env.npm_config_git_tag_version!=="" && process.env.npm_lifecycle_event==="version") execFileSync("git", ["add", "--", ...edits.map(([path]) => path)]);
