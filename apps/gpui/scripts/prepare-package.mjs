import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..')
const destination = process.argv[2]
if (!destination) throw new Error('Usage: node prepare-package.mjs <empty staging directory>')
const stage = path.resolve(destination, 'src-tauri')
const version = JSON.parse(await readFile(path.join(root, 'package.json'), 'utf8')).version
const binary = process.platform === 'win32' ? 'fileterm-gpui.exe' : 'fileterm-gpui'
const binaryPath = process.argv[3] ?? path.join(root, 'apps/gpui/target/release', binary)
await mkdir(path.join(stage, 'src'), { recursive: true })
await mkdir(path.join(stage, 'target', 'release'), { recursive: true })
await writeFile(
  path.join(stage, 'Cargo.toml'),
  `[package]\nname = "fileterm-gpui"\nversion = "${version}"\nedition = "2024"\ndescription = "FileTerm GPUI desktop"\nlicense = "MIT"\nauthors = ["FileTerm"]\n`
)
await writeFile(path.join(stage, 'src', 'main.rs'), 'fn main() {}\n')
const icons = [
  ['apps/tauri/src-tauri/icons/app/macos/icon.icns', 'icon.icns'],
  ['apps/tauri/src-tauri/icons/app/windows/glass-light.ico', 'icon.ico'],
  ['apps/tauri/src-tauri/icons/app/shared/glass-light-1024.png', 'icon.png']
]
for (const [source, target] of icons) await copyFile(path.join(root, source), path.join(stage, target))
await copyFile(binaryPath, path.join(stage, 'target/release', binary))
await writeFile(
  path.join(stage, 'tauri.conf.json'),
  JSON.stringify(
    {
      productName: 'FileTerm GPUI',
      version,
      identifier: 'com.fileterm.gpui',
      mainBinaryName: 'fileterm-gpui',
      bundle: { active: true, macOS: { signingIdentity: '-' }, icon: ['icon.icns', 'icon.ico', 'icon.png'] }
    },
    null,
    2
  ) + '\n'
)
console.log(`Prepared GPUI bundle staging directory: ${stage}`)
