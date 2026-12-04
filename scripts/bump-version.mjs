#!/usr/bin/env node
/**
 * 版本号递增脚本（打包前自动执行）。
 *
 * 单一事实来源：package.json 的 version。
 * gpui 分支上同步写入：
 *   - package.json
 *   - Cargo.toml            （[workspace.package].version，crates 都继承它）
 *   - Cargo.lock            （dm-app / dm-core 两条记录）
 * 若仍保留 Tauri 版，也一并同步 src-tauri 下的两处，避免两个版本号打架。
 *
 * 用法：
 *   node scripts/bump-version.mjs            # 默认 patch：1.0.0 -> 1.0.1
 *   node scripts/bump-version.mjs minor      # 1.0.0 -> 1.1.0
 *   node scripts/bump-version.mjs major      # 1.0.0 -> 2.0.0
 *   node scripts/bump-version.mjs 1.4.2      # 直接指定版本
 *   node scripts/bump-version.mjs patch --dry-run
 */
import { readFileSync, writeFileSync, existsSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'

const root = dirname(dirname(fileURLToPath(import.meta.url)))
const pkgPath = join(root, 'package.json')
const workspaceTomlPath = join(root, 'Cargo.toml')
const workspaceLockPath = join(root, 'Cargo.lock')
const tauriConfPath = join(root, 'src-tauri/tauri.conf.json')
const tauriCargoTomlPath = join(root, 'src-tauri/Cargo.toml')
const tauriLockPath = join(root, 'src-tauri/Cargo.lock')

const args = process.argv.slice(2)
const dryRun = args.includes('--dry-run')
const target = args.find((a) => !a.startsWith('-')) ?? 'patch'

const pkg = JSON.parse(readFileSync(pkgPath, 'utf-8'))
const current = pkg.version
const next = resolveVersion(current, target)

if (next === current) {
  console.log(`[bump] 版本号未变化（${current}），跳过`)
  process.exit(0)
}

if (dryRun) {
  console.log(`[bump] 预演：${current} -> ${next}`)
  process.exit(0)
}

// 1) package.json
replaceJsonVersion(pkgPath, next, 'package.json')

// 2) workspace Cargo.toml：只改 [workspace.package] 段
if (existsSync(workspaceTomlPath)) {
  const toml = readFileSync(workspaceTomlPath, 'utf-8')
  const re = /(\[workspace\.package\][\s\S]*?^version\s*=\s*")[^"]+(")/m
  if (re.test(toml)) {
    writeFileSync(workspaceTomlPath, toml.replace(re, `$1${next}$2`))
    console.log(`[bump] Cargo.toml                     ${current} -> ${next}`)
  }
}

// 3) workspace Cargo.lock：dm-app / dm-core
if (existsSync(workspaceLockPath)) {
  const lock = readFileSync(workspaceLockPath, 'utf-8')
  let nextLock = lock
  for (const crateName of ['dm-app', 'dm-core']) {
    const re = new RegExp(`(\\[\\[package\\]\\]\\nname = "${crateName}"\\nversion = ")[^"]+(")`)
    nextLock = nextLock.replace(re, `$1${next}$2`)
  }
  if (nextLock !== lock) {
    writeFileSync(workspaceLockPath, nextLock)
    console.log(`[bump] Cargo.lock                     ${current} -> ${next}`)
  }
}

// 4) 兼容仍保留的 Tauri 版
if (existsSync(tauriConfPath)) {
  replaceJsonVersion(tauriConfPath, next, 'src-tauri/tauri.conf.json')
}
if (existsSync(tauriCargoTomlPath)) {
  const toml = readFileSync(tauriCargoTomlPath, 'utf-8')
  const re = /(\[package\][\s\S]*?^version\s*=\s*")[^"]+(")/m
  if (re.test(toml)) {
    writeFileSync(tauriCargoTomlPath, toml.replace(re, `$1${next}$2`))
    console.log(`[bump] src-tauri/Cargo.toml           ${current} -> ${next}`)
  }
}
if (existsSync(tauriLockPath)) {
  const lock = readFileSync(tauriLockPath, 'utf-8')
  const re = /(\[\[package\]\]\nname = "desktop-monitor"\nversion = ")[^"]+(")/
  if (re.test(lock)) {
    writeFileSync(tauriLockPath, lock.replace(re, `$1${next}$2`))
    console.log(`[bump] src-tauri/Cargo.lock           ${current} -> ${next}`)
  }
}

console.log(`[bump] 完成：v${next}`)

/**
 * 只替换 JSON 顶层的 "version" 字段文本，避免整体重新序列化带来的格式噪音
 * （重新 stringify 会把 `["a", "b"]` 展开成多行，diff 很脏）。
 */
function replaceJsonVersion(filePath, next, label) {
  const raw = readFileSync(filePath, 'utf-8')
  const re = /(^ {2}"version"\s*:\s*")[^"]+(")/m
  if (!re.test(raw)) throw new Error(`未能在 ${label} 中找到顶层 version 字段`)
  writeFileSync(filePath, raw.replace(re, `$1${next}$2`))
  console.log(`[bump] ${label.padEnd(28)} -> ${next}`)
}

function resolveVersion(version, spec) {
  const m = /^(\d+)\.(\d+)\.(\d+)$/.exec(version)
  if (!m) throw new Error(`package.json 版本号格式不合法：${version}`)

  if (/^\d+\.\d+\.\d+$/.test(spec)) return spec

  let [major, minor, patch] = [Number(m[1]), Number(m[2]), Number(m[3])]
  switch (spec) {
    case 'major':
      major += 1
      minor = 0
      patch = 0
      break
    case 'minor':
      minor += 1
      patch = 0
      break
    case 'patch':
      patch += 1
      break
    default:
      throw new Error(`未知的版本参数：${spec}（可选 patch / minor / major / x.y.z）`)
  }
  return `${major}.${minor}.${patch}`
}
