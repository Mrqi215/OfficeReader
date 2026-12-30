import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const projectRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const buildArtifacts = [
  path.join(projectRoot, 'dist'),
  // Cargo uses the workspace root target directory. Removing it before a
  // package prevents old hashes and intermediate binaries from accumulating
  // across repeated Tauri builds.
  path.join(projectRoot, 'target'),
  // Keep cleaning this legacy location for workspaces that were built there.
  path.join(projectRoot, 'src-tauri', 'target'),
  path.join(projectRoot, 'src-tauri', 'target', 'release', 'bundle'),
];

for (const artifactPath of buildArtifacts) {
  fs.rmSync(artifactPath, { recursive: true, force: true });
}

console.log('已清理前端构建产物、Tauri 安装包和旧的 Cargo 打包缓存。');
