import { copyFile, mkdir, readdir, stat } from 'node:fs/promises'
import path from 'node:path'

const [stage, destination, platform, arch, version] = process.argv.slice(2)
if (!stage || !destination || !platform || !arch || !version) {
  throw new Error('Usage: node collect-package.mjs <stage> <output> <platform> <arch> <version>')
}
await mkdir(destination, { recursive: true })
const bundleRoot = path.join(stage, 'src-tauri', 'target', 'release', 'bundle')
const specs = {
  macos: [['dmg', '.dmg', `FileTerm-${version}-macos-${arch}-gpui.dmg`]],
  windows: [['nsis', '-setup.exe', `FileTerm-${version}-windows-${arch}-gpui-setup.exe`]],
  linux: [
    ['deb', '.deb', `FileTerm-${version}-linux-${arch}-gpui.deb`],
    ['rpm', '.rpm', `FileTerm-${version}-linux-${arch}-gpui.rpm`],
    ['appimage', '.AppImage', `FileTerm-${version}-linux-${arch}-gpui.AppImage`]
  ]
}[platform]
if (!specs) throw new Error(`Unsupported platform: ${platform}`)
for (const [directory, suffix, target] of specs) {
  const folder = path.join(bundleRoot, directory)
  const files = (await readdir(folder)).filter((file) => file.endsWith(suffix))
  if (files.length !== 1) throw new Error(`Expected one ${suffix} file in ${folder}, got ${files.length}`)
  const source = path.join(folder, files[0])
  if ((await stat(source)).size === 0) throw new Error(`Empty bundle: ${source}`)
  await copyFile(source, path.join(destination, target))
  console.log(`Collected ${target}`)
}
